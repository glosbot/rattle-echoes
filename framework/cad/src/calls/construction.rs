// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Planes, axes and points that help to draw.

use crate::calls::*;

classes! {
    /// The axes that a model made in a component. The three through its origin are not among them.
    ConstructionAxes: Thing {
        call add "add"(input: &ConstructionAxisInput) -> ConstructionAxis;
        call create_input "createInput"() -> ConstructionAxisInput;
    }

    ConstructionAxisInput: Thing {
        /// Where the two planes meet.
        call set_by_two_planes "setByTwoPlanes"(planar_entity_one: &dyn Pass, planar_entity_two: &dyn Pass) -> bool;
    }

    /// The planes that a model made in a component. The three through its origin are not among them.
    ConstructionPlanes: Thing {
        call add "add"(input: &ConstructionPlaneInput) -> ConstructionPlane;
        call create_input "createInput"() -> ConstructionPlaneInput;
        call item_by_name "itemByName"(name: &str) -> Option<ConstructionPlane>;
    }

    ConstructionPlaneInput: Thing {
        /// Through a line, turned away from a plane.
        call set_by_angle "setByAngle"(
            linear_entity: &dyn Pass,
            angle: &ValueInput,
            planar_entity: &dyn Pass,
        ) -> bool;
        /// Across a path. The distance runs from 0 at its start to 1 at its end.
        call set_by_distance_on_path "setByDistanceOnPath"(path_entity: &dyn Pass, distance: &ValueInput) -> bool;
        /// Parallel to a plane or a flat face, a distance along its normal.
        call set_by_offset "setByOffset"(planar_entity: &dyn Pass, offset: &ValueInput) -> bool;
        /// The first point is its origin and the second lies on its x axis.
        call set_by_three_points "setByThreePoints"(
            point_entity_one: &dyn Pass,
            point_entity_two: &dyn Pass,
            point_entity_three: &dyn Pass,
        ) -> bool;
    }

    ConstructionPlane: Thing {
        read component "component" -> Component;
        call delete_me "deleteMe"() -> bool;
        read error_or_warning_message "errorOrWarningMessage" -> String;
        read geometry "geometry" -> Plane;
        read health_state "healthState" -> FeatureHealthStates;
        read is_light_bulb_on "isLightBulbOn" -> bool;
        set set_is_light_bulb_on "isLightBulbOn"(is_light_bulb_on: bool);
        read name "name" -> String;
        set set_name "name"(name: &str);
        read transform "transform" -> Matrix3D;
        set set_transform "transform"(transform: &Matrix3D);
    }

    ConstructionAxis: Thing {
        call create_for_assembly_context "createForAssemblyContext"(occurrence: &Occurrence) -> ConstructionAxis;
        read is_light_bulb_on "isLightBulbOn" -> bool;
        set set_is_light_bulb_on "isLightBulbOn"(is_light_bulb_on: bool);
        read name "name" -> String;
        set set_name "name"(name: &str);
    }

    ConstructionPoint: Thing {
        read geometry "geometry" -> Point3D;
    }
}
