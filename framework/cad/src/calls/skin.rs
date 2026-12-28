// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Surfaces: thicken, offset, extend, shell.

use crate::calls::*;

classes! {
    ExtendFeatures: Thing {
        call add "add"(input: &ExtendFeatureInput) -> ExtendFeature;
        call create_input "createInput"(
            edges: &ObjectCollection,
            distance: &ValueInput,
            extend_type: SurfaceExtendTypes,
            is_chaining_enabled: Option<bool>,
        ) -> ExtendFeatureInput;
    }

    ExtendFeature: Feature {}

    ExtendFeatureInput: Thing {
        read distance "distance" -> ValueInput;
        set set_distance "distance"(distance: &ValueInput);
        read edges "edges" -> ObjectCollection;
        set set_edges "edges"(edges: &ObjectCollection);
    }

    OffsetFeatures: Thing {
        call add "add"(input: &OffsetFeatureInput) -> OffsetFeature;
        call create_input "createInput"(
            entities: &ObjectCollection,
            distance: &ValueInput,
            operation: FeatureOperations,
            is_chain_selection: Option<bool>,
        ) -> OffsetFeatureInput;
    }

    OffsetFeature: Feature {}

    OffsetFeatureInput: Thing {
        read distance "distance" -> ValueInput;
        set set_distance "distance"(distance: &ValueInput);
        read operation "operation" -> FeatureOperations;
        set set_operation "operation"(operation: FeatureOperations);
    }

    ShellFeatures: Thing {
        call add "add"(input: &ShellFeatureInput) -> ShellFeature;
        call create_input "createInput"(
            input_entities: &ObjectCollection,
            is_tangent_chain: Option<bool>,
        ) -> ShellFeatureInput;
    }

    ShellFeature: Feature {}

    ShellFeatureInput: Thing {}

    ThickenFeatures: Thing {
        call add "add"(input: &ThickenFeatureInput) -> ThickenFeature;
        call create_input "createInput"(
            input_faces: &ObjectCollection,
            thickness: &ValueInput,
            is_symmetric: bool,
            operation: FeatureOperations,
            is_chain_selection: Option<bool>,
        ) -> ThickenFeatureInput;
    }

    ThickenFeature: Feature {}

    ThickenFeatureInput: Thing {
        read is_symmetric "isSymmetric" -> bool;
        set set_is_symmetric "isSymmetric"(is_symmetric: bool);
        read operation "operation" -> FeatureOperations;
        set set_operation "operation"(operation: FeatureOperations);
        read thickness "thickness" -> ValueInput;
        set set_thickness "thickness"(thickness: &ValueInput);
    }
}
