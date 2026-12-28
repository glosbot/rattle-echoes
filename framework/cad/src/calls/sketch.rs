// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Sketches and the areas between their curves.

use crate::calls::*;

classes! {
    /// The sketches of a component.
    Sketches: Thing {
        /// A new, empty sketch on a plane or on a flat face.
        call add "add"(planar_entity: &dyn Pass) -> Sketch;
        read count "count" -> usize;
        call item "item"(index: usize) -> Sketch;
        call item_by_name "itemByName"(name: &str) -> Option<Sketch>;
    }

    Sketch: Thing {
        read bounding_box "boundingBox" -> BoundingBox3D;
        call delete_me "deleteMe"() -> bool;
        read geometric_constraints "geometricConstraints" -> GeometricConstraints;
        /// Not in Fusion's definition files.
        read is3_d_sketch "is3DSketch" -> bool;
        /// Python writes it into its own object, and nothing happens.
        set set_is3_d_sketch "is3DSketch"(is3_d_sketch: bool);
        /// While it is on, no areas are worked out. Areas are only worked out here when somebody asks.
        read is_compute_deferred "isComputeDeferred" -> bool;
        set set_is_compute_deferred "isComputeDeferred"(is_compute_deferred: bool);
        read is_fully_constrained "isFullyConstrained" -> bool;
        read is_visible "isVisible" -> bool;
        set set_is_visible "isVisible"(is_visible: bool);
        /// From the component into the sketch. On the planes XZ and YZ its axes do not run as one would guess.
        call model_to_sketch_space "modelToSketchSpace"(model_coordinate: &Point3D) -> Point3D;
        call move_ "move"(sketch_entities: &ObjectCollection, transform: &Matrix3D) -> bool;
        read name "name" -> String;
        set set_name "name"(name: &str);
        /// Not in Fusion's definition files any more.
        call offset "offset"(curves: &ObjectCollection, direction_point: &Point3D, offset: f64) -> ObjectCollection;
        /// Where the sketch's 0,0 lies in the component.
        read origin "origin" -> Point3D;
        /// The point at 0,0 that is always there and never moves.
        read origin_point "originPoint" -> SketchPoint;
        read profiles "profiles" -> Profiles;
        call project "project"(entity: &dyn Pass) -> ObjectCollection;
        read sketch_curves "sketchCurves" -> SketchCurves;
        read sketch_dimensions "sketchDimensions" -> SketchDimensions;
        read sketch_points "sketchPoints" -> SketchPoints;
        read sketch_texts "sketchTexts" -> SketchTexts;
        call sketch_to_model_space "sketchToModelSpace"(sketch_coordinate: &Point3D) -> Point3D;
        /// From the sketch into the component.
        read transform "transform" -> Matrix3D;
        read x_direction "xDirection" -> Vector3D;
        read y_direction "yDirection" -> Vector3D;
    }

    /// The areas between the curves of a sketch.
    Profiles: Thing {
        read count "count" -> usize;
        call item "item"(index: usize) -> Profile;
        each items "items" -> Vec<Profile>;
    }

    /// One area of a sketch. It becomes stale when the sketch changes.
    Profile: Thing {
        call area_properties "areaProperties"(accuracy: Option<CalculationAccuracy>) -> AreaProperties;
        read bounding_box "boundingBox" -> BoundingBox3D;
        read parent_sketch "parentSketch" -> Sketch;
        read profile_loops "profileLoops" -> ProfileLoops;
    }

    AreaProperties: Thing {
        read area "area" -> f64;
        read centroid "centroid" -> Point3D;
    }

    /// The borders of one area: the outer one and one for every hole.
    ProfileLoops: Thing {
        read count "count" -> usize;
        call item "item"(index: usize) -> ProfileLoop;
    }

    ProfileLoop: Thing {}
}
