// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Bodies, faces, edges and corners.

use crate::calls::*;

classes! {
    /// The bodies of a component, or those that a feature made or changed.
    BRepBodies: Thing {
        /// Puts a temporary body into the component. A parametric design needs an open base feature for it.
        call add "add"(body: &BRepBody, target_base_feature: Option<&BaseFeature>) -> BRepBody;
        read count "count" -> usize;
        call item "item"(index: usize) -> BRepBody;
        each items "items" -> Vec<BRepBody>;
    }

    /// A solid or a surface body.
    BRepBody: Thing {
        read appearance "appearance" -> Option<Appearance>;
        set set_appearance "appearance"(appearance: &Appearance);
        read area "area" -> f64;
        read attributes "attributes" -> Attributes;
        read bounding_box "boundingBox" -> BoundingBox3D;
        call copy_to_component "copyToComponent"(target: &dyn Pass) -> BRepBody;
        call create_for_assembly_context "createForAssemblyContext"(occurrence: &Occurrence) -> BRepBody;
        call delete_me "deleteMe"() -> bool;
        read edges "edges" -> BRepEdges;
        /// A name for the body that `Design.findEntityByToken` understands.
        read entity_token "entityToken" -> String;
        read faces "faces" -> BRepFaces;
        read is_light_bulb_on "isLightBulbOn" -> bool;
        set set_is_light_bulb_on "isLightBulbOn"(is_light_bulb_on: bool);
        /// False for a surface body.
        read is_solid "isSolid" -> bool;
        /// It and everything above it is switched on.
        read is_visible "isVisible" -> bool;
        set set_is_visible "isVisible"(is_visible: bool);
        read lumps "lumps" -> BRepLumps;
        read material "material" -> Material;
        set set_material "material"(material: &Material);
        call move_to_component "moveToComponent"(target: &dyn Pass) -> BRepBody;
        read name "name" -> String;
        set set_name "name"(name: &str);
        /// The body in its own component, when this one is seen through an occurrence. Otherwise None.
        read native_object "nativeObject" -> Option<BRepBody>;
        read opacity "opacity" -> f64;
        set set_opacity "opacity"(opacity: f64);
        read parent_component "parentComponent" -> Component;
        read physical_properties "physicalProperties" -> PhysicalProperties;
        /// Whether a point is inside, on the skin or outside.
        call point_containment "pointContainment"(point: &Point3D) -> PointContainment;
        /// Another text after every change of the shape.
        read revision_id "revisionId" -> String;
        read vertices "vertices" -> BRepVertices;
        /// In cubic centimetres.
        read volume "volume" -> f64;
    }

    PhysicalProperties: Thing {
        read area "area" -> f64;
        read center_of_mass "centerOfMass" -> Point3D;
        read volume "volume" -> f64;
    }

    /// The pieces of a body that do not touch.
    BRepLumps: Thing {
        read count "count" -> usize;
        call item "item"(index: usize) -> BRepLump;
    }

    BRepLump: Thing {
        read area "area" -> f64;
        read bounding_box "boundingBox" -> BoundingBox3D;
        read shells "shells" -> BRepShells;
    }

    /// Points along a curve. The first part of an answer says whether there was one.
    CurveEvaluator3D: Thing {
        call get_parameter_extents "getParameterExtents"() -> (bool, f64, f64);
        call get_point_at_parameter "getPointAtParameter"(parameter: f64) -> (bool, Point3D);
        /// Points that follow the curve no further away than the tolerance.
        call get_strokes "getStrokes"(from_parameter: f64, to_parameter: f64, tolerance: f64) -> (bool, Vec<Point3D>);
    }

    /// Points and normals of a face. The first part of an answer says whether there was one.
    SurfaceEvaluator: Thing {
        read area "area" -> f64;
        call get_normal_at_parameter "getNormalAtParameter"(parameter: &Point2D) -> (bool, Vector3D);
        call get_normal_at_point "getNormalAtPoint"(point: &Point3D) -> (bool, Vector3D);
        call get_point_at_parameter "getPointAtParameter"(parameter: &Point2D) -> (bool, Point3D);
        call is_parameter_on_face "isParameterOnFace"(parameter: &Point2D) -> bool;
        call parametric_range "parametricRange"() -> BoundingBox2D;
    }

    BRepFace: Thing {
        read area "area" -> f64;
        read bounding_box "boundingBox" -> BoundingBox3D;
        read centroid "centroid" -> Point3D;
        read edges "edges" -> BRepEdges;
        read entity_token "entityToken" -> String;
        read evaluator "evaluator" -> SurfaceEvaluator;
        /// The exact surface: a `Plane`, a `Cylinder`, ... Its normal may point into the body.
        read geometry "geometry" -> Surface;
        read loops "loops" -> BRepLoops;
        /// Some point well inside the face, even when its centre lies in a hole.
        read point_on_face "pointOnFace" -> Point3D;
        /// Counts within one version of the body. Fusion's own numbers are others.
        read temp_id "tempId" -> i64;
        read vertices "vertices" -> BRepVertices;
    }

    /// The borders of a face: the outer one and one for every hole.
    BRepLoops: Thing {
        read count "count" -> usize;
        call item "item"(index: usize) -> BRepLoop;
    }

    BRepLoop: Thing {
        read bounding_box "boundingBox" -> BoundingBox3D;
        read edges "edges" -> BRepEdges;
    }

    /// The edges of a body, a face or a loop.
    BRepEdges: Thing {
        read count "count" -> usize;
        call item "item"(index: usize) -> BRepEdge;
        each items "items" -> Vec<BRepEdge>;
    }

    BRepEdge: Thing {
        read bounding_box "boundingBox" -> BoundingBox3D;
        read end_vertex "endVertex" -> BRepVertex;
        read entity_token "entityToken" -> String;
        read evaluator "evaluator" -> CurveEvaluator3D;
        /// The two faces that meet there, or one at a free border.
        read faces "faces" -> BRepFaces;
        read geometry "geometry" -> Curve3D;
        read length "length" -> f64;
        read start_vertex "startVertex" -> BRepVertex;
        /// Those that run on smoothly from it, and itself.
        read tangentially_connected_edges "tangentiallyConnectedEdges" -> ObjectCollection;
        /// Counts within one version of the body. Fusion's own numbers are others.
        read temp_id "tempId" -> i64;
    }

    /// A corner of a body.
    BRepVertex: Thing {
        read geometry "geometry" -> Point3D;
    }

    /// The faces of a body, or those that a feature made.
    BRepFaces: Thing {
        read count "count" -> usize;
        call item "item"(index: usize) -> BRepFace;
        each items "items" -> Vec<BRepFace>;
    }
}
