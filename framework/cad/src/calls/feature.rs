// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What all features have, and how far they go.

use crate::calls::*;

classes! {
    /// How far a feature goes.
    ExtentDefinition: Thing {}

    DistanceExtentDefinition: ExtentDefinition {
        make create "create"(distance: &ValueInput) -> DistanceExtentDefinition;
    }

    OffsetStartDefinition: ExtentDefinition {
        make create "create"(offset: &ValueInput) -> OffsetStartDefinition;
    }

    /// The curves that guide a loft beside its sections.
    LoftCenterLineOrRails: Thing {
        call add_rail "addRail"(entity: &dyn Pass) -> LoftCenterLineOrRail;
    }

    LoftCenterLineOrRail: Thing {
        read entity "entity" -> Thing;
        set set_entity "entity"(entity: &dyn Pass);
    }

    Features: Thing {
        read base_features "baseFeatures" -> BaseFeatures;
        read chamfer_features "chamferFeatures" -> ChamferFeatures;
        read circular_pattern_features "circularPatternFeatures" -> CircularPatternFeatures;
        read combine_features "combineFeatures" -> CombineFeatures;
        read copy_paste_bodies "copyPasteBodies" -> CopyPasteBodies;
        read count "count" -> usize;
        call create_path "createPath"(curve: &dyn Pass, is_chain: Option<bool>) -> Path;
        read extrude_features "extrudeFeatures" -> ExtrudeFeatures;
        read fillet_features "filletFeatures" -> FilletFeatures;
        call item "item"(index: usize) -> Feature;
        each items "items" -> Vec<Feature>;
        read loft_features "loftFeatures" -> LoftFeatures;
        read mirror_features "mirrorFeatures" -> MirrorFeatures;
        read move_features "moveFeatures" -> MoveFeatures;
        read rectangular_pattern_features "rectangularPatternFeatures" -> RectangularPatternFeatures;
        read remove_features "removeFeatures" -> RemoveFeatures;
        read revolve_features "revolveFeatures" -> RevolveFeatures;
        read scale_features "scaleFeatures" -> ScaleFeatures;
        read split_body_features "splitBodyFeatures" -> SplitBodyFeatures;
        read sweep_features "sweepFeatures" -> SweepFeatures;
    }

    /// One step of the history.
    Feature: Thing {
        /// Those that it made or changed and that are still there.
        read bodies "bodies" -> BRepBodies;
        call delete_me "deleteMe"() -> bool;
        read error_or_warning_message "errorOrWarningMessage" -> String;
        /// The faces of its bodies that it made. A cut into empty space has none and is healthy all the same.
        read faces "faces" -> BRepFaces;
        read health_state "healthState" -> FeatureHealthStates;
        read is_suppressed "isSuppressed" -> bool;
        set set_is_suppressed "isSuppressed"(is_suppressed: bool);
        read name "name" -> String;
        set set_name "name"(name: &str);
    }

    /// Curves one after the other, for sweeps and planes.
    Path: Thing {
        make create "create"(curves: &dyn Pass, chain_options: ChainedCurveOptions) -> Path;
    }
}
