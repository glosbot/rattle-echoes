// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Components, the places where they stand, and joints between them.

use crate::calls::*;

classes! {
    /// The joints that move parts into place.
    Joints: Thing {
        read count "count" -> usize;
        call item "item"(index: usize) -> Joint;
    }

    Joint: Thing {
        read name "name" -> String;
    }

    BaseComponent: Thing {
        /// Every place of a component below this one, on all levels.
        read all_occurrences "allOccurrences" -> OccurrenceList;
        read b_rep_bodies "bRepBodies" -> BRepBodies;
        read canvases "canvases" -> Canvases;
        read construction_planes "constructionPlanes" -> ConstructionPlanes;
        read name "name" -> String;
        set set_name "name"(name: &str);
        read occurrences "occurrences" -> Occurrences;
        call occurrences_by_component "occurrencesByComponent"(component: &Component) -> OccurrenceList;
        read parent_design "parentDesign" -> Design;
    }

    Component: BaseComponent {
        read as_built_joints "asBuiltJoints" -> AsBuiltJoints;
        read attributes "attributes" -> Attributes;
        /// Around all that is in the component.
        read bounding_box "boundingBox" -> BoundingBox3D;
        read construction_axes "constructionAxes" -> ConstructionAxes;
        call create_open_profile "createOpenProfile"(curves: &dyn Pass, chain_curves: Option<bool>) -> Profile;
        read features "features" -> Features;
        read is_construction_folder_light_bulb_on "isConstructionFolderLightBulbOn" -> bool;
        set set_is_construction_folder_light_bulb_on "isConstructionFolderLightBulbOn"(
            is_construction_folder_light_bulb_on: bool,
        );
        read is_sketch_folder_light_bulb_on "isSketchFolderLightBulbOn" -> bool;
        set set_is_sketch_folder_light_bulb_on "isSketchFolderLightBulbOn"(is_sketch_folder_light_bulb_on: bool);
        read joints "joints" -> Joints;
        read origin_construction_point "originConstructionPoint" -> ConstructionPoint;
        read sketches "sketches" -> Sketches;
        read x_construction_axis "xConstructionAxis" -> ConstructionAxis;
        read x_y_construction_plane "xYConstructionPlane" -> ConstructionPlane;
        read x_z_construction_plane "xZConstructionPlane" -> ConstructionPlane;
        read y_construction_axis "yConstructionAxis" -> ConstructionAxis;
        read y_z_construction_plane "yZConstructionPlane" -> ConstructionPlane;
        read z_construction_axis "zConstructionAxis" -> ConstructionAxis;
    }

    Components: Thing {
        read count "count" -> usize;
        call item "item"(index: usize) -> Component;
    }

    /// The parts that stand directly in a component.
    Occurrences: Thing {
        /// A component of this document once more, placed by the matrix.
        call add_existing_component "addExistingComponent"(component: &Component, transform: &Matrix3D) -> Occurrence;
        /// An empty component, placed by the matrix.
        call add_new_component "addNewComponent"(transform: &Matrix3D) -> Occurrence;
        read count "count" -> usize;
        call item "item"(index: usize) -> Occurrence;
    }

    /// One place where a component stands. What is reached through it is seen from the root.
    Occurrence: Thing {
        read as_built_joints "asBuiltJoints" -> AsBuiltJointList;
        read bounding_box "boundingBox" -> BoundingBox3D;
        read b_rep_bodies "bRepBodies" -> BRepBodies;
        read child_occurrences "childOccurrences" -> OccurrenceList;
        read component "component" -> Component;
        /// The same occurrence, seen through one that stands higher up.
        call create_for_assembly_context "createForAssemblyContext"(occurrence: &Occurrence) -> Occurrence;
        call delete_me "deleteMe"() -> bool;
        read entity_token "entityToken" -> String;
        read is_light_bulb_on "isLightBulbOn" -> bool;
        set set_is_light_bulb_on "isLightBulbOn"(is_light_bulb_on: bool);
        read name "name" -> String;
        /// The older form of `transform2`, no longer in Fusion's definition files.
        read transform "transform" -> Matrix3D;
        set set_transform "transform"(transform: &Matrix3D);
        /// Where it stands, seen from the root. Only an occurrence that was reached from the root has it.
        read transform2 "transform2" -> Matrix3D;
        set set_transform2 "transform2"(transform2: &Matrix3D);
    }

    OccurrenceList: Thing {
        read count "count" -> usize;
        call item "item"(index: usize) -> Occurrence;
        each items "items" -> Vec<Occurrence>;
    }

    AsBuiltJoints: Thing {
        call add "add"(input: &AsBuiltJointInput) -> AsBuiltJoint;
        read count "count" -> usize;
        call create_input "createInput"(
            occurrence_one: &Occurrence,
            occurrence_two: &Occurrence,
            geometry: Option<&JointGeometry>,
        ) -> AsBuiltJointInput;
        call item "item"(index: usize) -> AsBuiltJoint;
    }

    AsBuiltJointInput: Thing {
        read geometry "geometry" -> Option<JointGeometry>;
        set set_geometry "geometry"(geometry: &JointGeometry);
    }

    AsBuiltJointList: Thing {}

    AsBuiltJoint: Thing {
        read name "name" -> String;
    }

    JointGeometry: Thing {}
}
