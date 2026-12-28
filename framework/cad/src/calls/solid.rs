// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Extrude, revolve, sweep and loft.

use crate::calls::*;

classes! {
    ExtrudeFeatures: Thing {
        call add "add"(input: &ExtrudeFeatureInput) -> ExtrudeFeature;
        call add_simple "addSimple"(
            profile: &dyn Pass,
            distance: &ValueInput,
            operation: FeatureOperations,
        ) -> ExtrudeFeature;
        read count "count" -> usize;
        call create_input "createInput"(profile: &dyn Pass, operation: FeatureOperations) -> ExtrudeFeatureInput;
        call item "item"(index: usize) -> ExtrudeFeature;
        call item_by_name "itemByName"(name: &str) -> Option<ExtrudeFeature>;
    }

    ExtrudeFeature: Feature {
        /// Those that close it at its far end.
        read end_faces "endFaces" -> BRepFaces;
    }

    /// The settings of an extrusion before it is made.
    ExtrudeFeatureInput: Thing {
        read is_solid "isSolid" -> bool;
        set set_is_solid "isSolid"(is_solid: bool);
        read operation "operation" -> FeatureOperations;
        set set_operation "operation"(operation: FeatureOperations);
        read participant_bodies "participantBodies" -> Option<Vec<BRepBody>>;
        /// The bodies that the feature may change. Without them it may change every visible body of the component.
        set set_participant_bodies "participantBodies"(bodies: &[BRepBody]);
        /// Fusion wants a list and refuses a collection. For designs that give it one all the same.
        set set_participant_collection "participantBodies"(bodies: &ObjectCollection);
        read profile "profile" -> Thing;
        set set_profile "profile"(profile: &dyn Pass);
        /// Through everything. Not in Fusion's definition files any more.
        call set_all_extent "setAllExtent"(direction: ExtentDirections) -> bool;
        call set_distance_extent "setDistanceExtent"(is_symmetric: bool, distance: &ValueInput) -> bool;
        call set_one_side_extent "setOneSideExtent"(
            extent: &ExtentDefinition,
            direction: ExtentDirections,
            taper_angle: Option<&ValueInput>,
        ) -> bool;
        /// To both sides of the sketch. `isFullLength` says whether the distance is the whole length or half of it.
        call set_symmetric_extent "setSymmetricExtent"(
            distance: &ValueInput,
            is_full_length: bool,
            taper_angle: Option<&ValueInput>,
        ) -> bool;
        /// Where it starts, when that is not the sketch.
        read start_extent "startExtent" -> Option<ExtentDefinition>;
        set set_start_extent "startExtent"(start_extent: &ExtentDefinition);
        /// Not in Fusion's definition files. Whether Fusion heeds it is not known; an older rebuild of it in Python does.
        read taper_angle "taperAngle" -> Option<ValueInput>;
        set set_taper_angle "taperAngle"(taper_angle: &ValueInput);
        call set_two_sides_extent "setTwoSidesExtent"(
            side_one_extent: &ExtentDefinition,
            side_two_extent: &ExtentDefinition,
        ) -> bool;
    }

    LoftFeatures: Thing {
        call add "add"(input: &LoftFeatureInput) -> LoftFeature;
        call create_input "createInput"(operation: FeatureOperations) -> LoftFeatureInput;
    }

    LoftFeatureInput: Thing {
        read center_line_or_rails "centerLineOrRails" -> LoftCenterLineOrRails;
        read is_solid "isSolid" -> bool;
        set set_is_solid "isSolid"(is_solid: bool);
        read loft_sections "loftSections" -> LoftSections;
        read operation "operation" -> FeatureOperations;
        set set_operation "operation"(operation: FeatureOperations);
    }

    LoftSections: Thing {
        /// The next shape on the way: an area, a face or a path.
        call add "add"(entity: &dyn Pass) -> LoftSection;
    }

    LoftSection: Thing {
        read entity "entity" -> Thing;
        set set_entity "entity"(entity: &dyn Pass);
    }

    LoftFeature: Feature {}

    RevolveFeatures: Thing {
        call add "add"(input: &RevolveFeatureInput) -> RevolveFeature;
        call create_input "createInput"(
            profile: &dyn Pass,
            axis: &dyn Pass,
            operation: FeatureOperations,
        ) -> RevolveFeatureInput;
    }

    RevolveFeatureInput: Thing {
        read axis "axis" -> Thing;
        set set_axis "axis"(axis: &dyn Pass);
        read is_solid "isSolid" -> bool;
        set set_is_solid "isSolid"(is_solid: bool);
        read operation "operation" -> FeatureOperations;
        set set_operation "operation"(operation: FeatureOperations);
        read participant_bodies "participantBodies" -> Option<Vec<BRepBody>>;
        set set_participant_bodies "participantBodies"(participant_bodies: &[BRepBody]);
        read profile "profile" -> Thing;
        set set_profile "profile"(profile: &dyn Pass);
        /// `isSymmetric` turns half of the angle to each side.
        call set_angle_extent "setAngleExtent"(is_symmetric: bool, angle: &ValueInput) -> bool;
    }

    RevolveFeature: Feature {}

    SweepFeatures: Thing {
        call add "add"(input: &SweepFeatureInput) -> SweepFeature;
        call create_input "createInput"(
            profile: &dyn Pass,
            path: &Path,
            operation: FeatureOperations,
        ) -> SweepFeatureInput;
    }

    SweepFeatureInput: Thing {
        read is_solid "isSolid" -> bool;
        set set_is_solid "isSolid"(is_solid: bool);
        read operation "operation" -> FeatureOperations;
        set set_operation "operation"(operation: FeatureOperations);
        read path "path" -> Path;
        set set_path "path"(path: &Path);
        read profile "profile" -> Thing;
        set set_profile "profile"(profile: &dyn Pass);
        read twist_angle "twistAngle" -> Option<ValueInput>;
        set set_twist_angle "twistAngle"(twist_angle: &ValueInput);
    }

    SweepFeature: Feature {}
}
