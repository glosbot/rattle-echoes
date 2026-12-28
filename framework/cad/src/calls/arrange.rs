// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Features that move, copy, join and repeat bodies.

use crate::calls::*;

classes! {
    BaseFeatures: Thing {
        call add "add"() -> BaseFeature;
    }

    /// A box in the history for bodies that were made without history. They can be added between start and finish.
    BaseFeature: Feature {
        call finish_edit "finishEdit"() -> bool;
        call start_edit "startEdit"() -> bool;
    }

    CombineFeatures: Thing {
        call add "add"(input: &CombineFeatureInput) -> CombineFeature;
        call create_input "createInput"(
            target_body: &BRepBody,
            tool_bodies: &ObjectCollection,
        ) -> CombineFeatureInput;
    }

    CombineFeatureInput: Thing {
        read is_keep_tool_bodies "isKeepToolBodies" -> bool;
        set set_is_keep_tool_bodies "isKeepToolBodies"(is_keep_tool_bodies: bool);
        read is_new_component "isNewComponent" -> bool;
        set set_is_new_component "isNewComponent"(is_new_component: bool);
        read operation "operation" -> FeatureOperations;
        set set_operation "operation"(operation: FeatureOperations);
    }

    CombineFeature: Feature {}

    CopyPasteBodies: Thing {
        call add "add"(source_body: &dyn Pass) -> CopyPasteBody;
    }

    CopyPasteBody: Feature {}

    MirrorFeatures: Thing {
        call add "add"(input: &MirrorFeatureInput) -> MirrorFeature;
        call create_input "createInput"(
            input_entities: &ObjectCollection,
            mirror_plane: &dyn Pass,
        ) -> MirrorFeatureInput;
    }

    MirrorFeatureInput: Thing {}

    MirrorFeature: Feature {}

    MoveFeatures: Thing {
        call add "add"(input: &MoveFeatureInput) -> MoveFeature;
        read count "count" -> usize;
        /// The older way, with the matrix at once.
        call create_input "createInput"(input_entities: &ObjectCollection, transform: &Matrix3D) -> MoveFeatureInput;
        call create_input2 "createInput2"(input_entities: &ObjectCollection) -> MoveFeatureInput;
        call item "item"(index: usize) -> MoveFeature;
    }

    MoveFeatureInput: Thing {
        call define_as_free_move "defineAsFreeMove"(transform: &Matrix3D) -> bool;
    }

    MoveFeature: Feature {}

    RemoveFeatures: Thing {
        /// The body is gone from here on. The history keeps it before this step.
        call add "add"(item_to_remove: &dyn Pass) -> RemoveFeature;
    }

    RemoveFeature: Feature {}

    ScaleFeatures: Thing {
        call add "add"(input: &ScaleFeatureInput) -> ScaleFeature;
        call create_input "createInput"(
            input_entities: &ObjectCollection,
            point: &dyn Pass,
            scale_factor: &ValueInput,
        ) -> ScaleFeatureInput;
    }

    ScaleFeatureInput: Thing {
        read point "point" -> Thing;
        set set_point "point"(point: &dyn Pass);
    }

    ScaleFeature: Feature {}

    SplitBodyFeatures: Thing {
        call add "add"(input: &SplitBodyFeatureInput) -> SplitBodyFeature;
        call create_input "createInput"(
            split_bodies: &dyn Pass,
            splitting_tool: &dyn Pass,
            is_splitting_tool_extended: bool,
        ) -> SplitBodyFeatureInput;
    }

    SplitBodyFeatureInput: Thing {}

    SplitBodyFeature: Feature {}

    CircularPatternFeatures: Thing {
        call add "add"(input: &CircularPatternFeatureInput) -> CircularPatternFeature;
        call create_input "createInput"(
            input_entities: &ObjectCollection,
            axis: &dyn Pass,
        ) -> CircularPatternFeatureInput;
    }

    CircularPatternFeatureInput: Thing {
        read axis "axis" -> Thing;
        set set_axis "axis"(axis: &dyn Pass);
        read is_symmetric "isSymmetric" -> bool;
        set set_is_symmetric "isSymmetric"(is_symmetric: bool);
        /// How many there are in the end, the first one included.
        read quantity "quantity" -> Option<ValueInput>;
        set set_quantity "quantity"(quantity: &ValueInput);
        /// From the first to the last one. At a full turn the last one is left out, because it would lie on the
        /// first.
        read total_angle "totalAngle" -> Option<ValueInput>;
        set set_total_angle "totalAngle"(total_angle: &ValueInput);
    }

    CircularPatternFeature: Feature {}

    RectangularPatternFeatures: Thing {
        call add "add"(input: &RectangularPatternFeatureInput) -> RectangularPatternFeature;
        call create_input "createInput"(
            input_entities: &ObjectCollection,
            direction_one_entity: &dyn Pass,
            quantity_one: &ValueInput,
            distance_one: &ValueInput,
            pattern_distance_type: PatternDistanceType,
        ) -> RectangularPatternFeatureInput;
    }

    RectangularPatternFeatureInput: Thing {
        call set_direction_two "setDirectionTwo"(
            direction_two_entity: &dyn Pass,
            quantity_two: &ValueInput,
            distance_two: &ValueInput,
        ) -> bool;
        set set_direction_two_entity "directionTwoEntity"(direction_two_entity: &dyn Pass);
        set set_distance_two "distanceTwo"(distance_two: &ValueInput);
        set set_quantity_two "quantityTwo"(quantity_two: &ValueInput);
    }

    RectangularPatternFeature: Feature {}
}
