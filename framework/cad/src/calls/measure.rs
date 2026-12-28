// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Measuring, and bodies that lie in each other.

use crate::calls::*;

classes! {
    InterferenceInput: Thing {
        /// Faces that only touch count too.
        read are_coincident_faces_included "areCoincidentFacesIncluded" -> bool;
        set set_are_coincident_faces_included "areCoincidentFacesIncluded"(are_coincident_faces_included: bool);
    }

    InterferenceResults: Thing {
        read count "count" -> usize;
        call item "item"(index: usize) -> InterferenceResult;
    }

    InterferenceResult: Thing {
        read entity_one "entityOne" -> Thing;
        read entity_two "entityTwo" -> Thing;
        /// The shared room as a body of its own.
        read interference_body "interferenceBody" -> BRepBody;
    }

    MeasureManager: Thing {
        /// The smallest box with these directions around something.
        call get_oriented_bounding_box "getOrientedBoundingBox"(
            geometry: &dyn Pass,
            length_vector: &Vector3D,
            width_vector: &Vector3D,
        ) -> OrientedBoundingBox3D;
        /// The shortest way between two things.
        call measure_minimum_distance "measureMinimumDistance"(
            geometry_one: &dyn Pass,
            geometry_two: &dyn Pass,
        ) -> MeasureResults;
    }

    MeasureResults: Thing {
        /// In centimetres or radians.
        read value "value" -> f64;
    }

    /// One closed skin of a body. A cavity has its own.
    BRepShell: Thing {
        read area "area" -> f64;
        read bounding_box "boundingBox" -> BoundingBox3D;
    }

    BRepShells: Thing {
        read count "count" -> usize;
        call item "item"(index: usize) -> BRepShell;
    }

    /// The corners of a body or a face.
    BRepVertices: Thing {
        read count "count" -> usize;
        call item "item"(index: usize) -> BRepVertex;
        each items "items" -> Vec<BRepVertex>;
    }

    /// The bodies that are only triangles.
    MeshBodies: Thing {
        read count "count" -> usize;
        call item "item"(index: usize) -> MeshBody;
    }

    MeshBody: Thing {
        read area "area" -> f64;
        read bounding_box "boundingBox" -> BoundingBox3D;
    }
}
