// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Bodies that are made without history.

use crate::calls::*;

classes! {
    /// A body that is put together by hand from surfaces, curves and corners.
    BRepBodyDefinition: Thing {
        make create "create"() -> BRepBodyDefinition;
        /// It fails when the parts do not fit.
        call create_body "createBody"() -> BRepBody;
        /// None when the parts do not fit.
        call try_create_body "createBody"() -> Option<BRepBody>;
        call create_edge_definition_by_curve "createEdgeDefinitionByCurve"(
            start_vertex: &BRepVertexDefinition,
            end_vertex: &BRepVertexDefinition,
            model_space_curve: &Curve3D,
        ) -> BRepEdgeDefinition;
        call create_vertex_definition "createVertexDefinition"(position: &Point3D) -> BRepVertexDefinition;
        read do_full_healing "doFullHealing" -> bool;
        set set_do_full_healing "doFullHealing"(do_full_healing: bool);
        read lump_definitions "lumpDefinitions" -> BRepLumpDefinitions;
    }

    BRepLumpDefinitions: Thing {
        call add "add"() -> BRepLumpDefinition;
    }

    BRepLumpDefinition: Thing {
        read shell_definitions "shellDefinitions" -> BRepShellDefinitions;
    }

    BRepShellDefinitions: Thing {
        call add "add"() -> BRepShellDefinition;
    }

    BRepShellDefinition: Thing {
        read face_definitions "faceDefinitions" -> BRepFaceDefinitions;
    }

    BRepFaceDefinitions: Thing {
        call add "add"(surface_geometry: &Surface, is_param_reversed: bool) -> BRepFaceDefinition;
    }

    BRepFaceDefinition: Thing {
        read loop_definitions "loopDefinitions" -> BRepLoopDefinitions;
    }

    BRepLoopDefinitions: Thing {
        call add "add"() -> BRepLoopDefinition;
    }

    BRepLoopDefinition: Thing {
        read b_rep_co_edge_definitions "bRepCoEdgeDefinitions" -> BRepCoEdgeDefinitions;
    }

    BRepCoEdgeDefinitions: Thing {
        call add "add"(edge_definition: &BRepEdgeDefinition, is_opposed_to_edge: bool) -> BRepCoEdgeDefinition;
    }

    BRepCoEdgeDefinition: Thing {}

    BRepEdgeDefinition: Thing {}

    BRepVertexDefinition: Thing {
        read position "position" -> Point3D;
        set set_position "position"(position: &Point3D);
    }

    /// Makes bodies that stand in no component, without history. `BRepBodies.add` puts them into one.
    TemporaryBRepManager: Thing {
        /// Changes the first body itself. False when nothing came out of it.
        call boolean_operation "booleanOperation"(
            target_body: &BRepBody,
            tool_body: &BRepBody,
            boolean_type: BooleanTypes,
        ) -> bool;
        call copy "copy"(b_rep_entity: &dyn Pass) -> BRepBody;
        call create_box "createBox"(box_: &OrientedBoundingBox3D) -> BRepBody;
        /// A radius of 0 gives a tip.
        call create_cylinder_or_cone "createCylinderOrCone"(
            point_one: &Point3D,
            point_one_radius: f64,
            point_two: &Point3D,
            point_two_radius: f64,
        ) -> BRepBody;
        /// The minor radius at the second end follows from the other three.
        call create_elliptical_cylinder_or_cone "createEllipticalCylinderOrCone"(
            point_one: &Point3D,
            point_one_major_radius: f64,
            point_one_minor_radius: f64,
            point_two: &Point3D,
            point_two_major_radius: f64,
            major_axis_direction: &Vector3D,
        ) -> BRepBody;
        call create_sphere "createSphere"(center: &Point3D, radius: f64) -> BRepBody;
        make get "get"() -> TemporaryBRepManager;
        call transform "transform"(body: &BRepBody, transform: &Matrix3D) -> bool;
    }
}
