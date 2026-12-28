// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Fillets and chamfers.

use crate::calls::*;

classes! {
    ChamferFeatures: Thing {
        call add "add"(input: &ChamferFeatureInput) -> ChamferFeature;
        read count "count" -> usize;
        /// The older way: the edges are given here and not with the distance.
        call create_input "createInput"(edges: &ObjectCollection, is_tangent_chain: bool) -> ChamferFeatureInput;
        call create_input2 "createInput2"() -> ChamferFeatureInput;
        call item "item"(index: usize) -> ChamferFeature;
    }

    ChamferFeatureInput: Thing {
        read chamfer_edge_sets "chamferEdgeSets" -> ChamferEdgeSets;
        call set_to_equal_distance "setToEqualDistance"(distance: &ValueInput) -> bool;
        call set_to_two_distances "setToTwoDistances"(distance_one: &ValueInput, distance_two: &ValueInput) -> bool;
    }

    ChamferFeature: Feature {}

    FilletFeatures: Thing {
        call add "add"(input: &FilletFeatureInput) -> FilletFeature;
        read count "count" -> usize;
        call create_input "createInput"() -> FilletFeatureInput;
        call item "item"(index: usize) -> FilletFeature;
    }

    FilletFeatureInput: Thing {
        /// The older way to `edgeSetInputs`. Fusion still has it, its definition files do not.
        call add_constant_radius_edge_set "addConstantRadiusEdgeSet"(
            edges: &ObjectCollection,
            radius: &ValueInput,
            is_tangent_chain: bool,
        ) -> bool;
        read edge_set_inputs "edgeSetInputs" -> FilletEdgeSetInputs;
        read is_rolling_ball_corner "isRollingBallCorner" -> bool;
        set set_is_rolling_ball_corner "isRollingBallCorner"(is_rolling_ball_corner: bool);
    }

    /// The groups of edges of one fillet, each with its radius.
    FilletEdgeSetInputs: Thing {
        /// `isTangentChain` also takes the edges that run on smoothly from the given ones.
        call add_constant_radius_edge_set "addConstantRadiusEdgeSet"(
            entities: &ObjectCollection,
            radius: &ValueInput,
            is_tangent_chain: bool,
        ) -> ConstantRadiusFilletEdgeSetInput;
    }

    FilletEdgeSetInput: Thing {}

    ConstantRadiusFilletEdgeSetInput: FilletEdgeSetInput {
        read radius "radius" -> ValueInput;
        set set_radius "radius"(radius: &ValueInput);
    }

    FilletFeature: Feature {}

    /// The groups of edges of one chamfer, each with its size.
    ChamferEdgeSets: Thing {
        call add_distance_and_angle_chamfer_edge_set "addDistanceAndAngleChamferEdgeSet"(
            edges: &ObjectCollection,
            distance: &ValueInput,
            angle: &ValueInput,
            is_flipped: bool,
            is_tangent_chain: bool,
        ) -> bool;
        call add_equal_distance_chamfer_edge_set "addEqualDistanceChamferEdgeSet"(
            edges: &ObjectCollection,
            distance: &ValueInput,
            is_tangent_chain: bool,
        ) -> bool;
    }
}
