// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Points and curves of a sketch.

use crate::calls::*;

classes! {
    /// One curve of the border of an area.
    ProfileCurve: Thing {
        read bounding_box "boundingBox" -> BoundingBox3D;
    }

    SketchEllipse: SketchCurve {
        read geometry "geometry" -> Ellipse3D;
    }

    SketchEllipses: Thing {
        call add "add"(center_point: &dyn Pass, major_axis_point: &Point3D, point: &Point3D) -> SketchEllipse;
    }

    SketchEllipticalArc: SketchCurve {
        read geometry "geometry" -> EllipticalArc3D;
    }

    SketchConicCurve: SketchCurve {
        read evaluator "evaluator" -> CurveEvaluator3D;
        read geometry "geometry" -> NurbsCurve3D;
    }

    SketchControlPointSpline: SketchCurve {
        read evaluator "evaluator" -> CurveEvaluator3D;
        read geometry "geometry" -> NurbsCurve3D;
    }

    SketchFixedSpline: SketchCurve {
        read evaluator "evaluator" -> CurveEvaluator3D;
        read geometry "geometry" -> NurbsCurve3D;
    }

    SketchCurves: Thing {
        read count "count" -> usize;
        call item "item"(index: usize) -> SketchCurve;
        read sketch_arcs "sketchArcs" -> SketchArcs;
        read sketch_circles "sketchCircles" -> SketchCircles;
        read sketch_ellipses "sketchEllipses" -> SketchEllipses;
        read sketch_fitted_splines "sketchFittedSplines" -> SketchFittedSplines;
        read sketch_lines "sketchLines" -> SketchLines;
    }

    /// A point, a curve or a text of a sketch.
    SketchEntity: Thing {
        read bounding_box "boundingBox" -> BoundingBox3D;
        call delete_me "deleteMe"() -> bool;
        read geometric_constraints "geometricConstraints" -> GeometricConstraintList;
        read is_fixed "isFixed" -> bool;
        set set_is_fixed "isFixed"(is_fixed: bool);
        read parent_sketch "parentSketch" -> Sketch;
    }

    SketchCurve: SketchEntity {
        /// Makes the end nearest to the point longer, up to the next curve.
        call extend "extend"(end_point: &Point3D, create_constraints: Option<bool>) -> ObjectCollection;
        /// Construction curves help to draw. They bound no area.
        read is_construction "isConstruction" -> bool;
        set set_is_construction "isConstruction"(is_construction: bool);
    }

    SketchLine: SketchCurve {
        read end_sketch_point "endSketchPoint" -> SketchPoint;
        read geometry "geometry" -> Line3D;
        read start_sketch_point "startSketchPoint" -> SketchPoint;
    }

    /// The straight lines of a sketch.
    SketchLines: Thing {
        /// Each end is a `Point3D` or a `SketchPoint`. A line that starts at a sketch point hangs on it.
        call add_by_two_points "addByTwoPoints"(start_point: &dyn Pass, end_point: &dyn Pass) -> SketchLine;
        /// The four lines run around from the first corner. They share their corners.
        call add_two_point_rectangle "addTwoPointRectangle"(
            point_one: &dyn Pass,
            point_two: &dyn Pass,
        ) -> SketchLineList;
        read count "count" -> usize;
        call item "item"(index: usize) -> SketchLine;
    }

    /// Several lines that were made together.
    SketchLineList: Thing {
        read count "count" -> usize;
        call item "item"(index: usize) -> SketchLine;
        each items "items" -> Vec<SketchLine>;
    }

    SketchArcs: Thing {
        /// Counter-clockwise for a positive angle.
        call add_by_center_start_sweep "addByCenterStartSweep"(
            center_point: &dyn Pass,
            start_point: &dyn Pass,
            sweep_angle: f64,
        ) -> SketchArc;
        /// From the first to the last, through the one between.
        call add_by_three_points "addByThreePoints"(
            start_point: &dyn Pass,
            point: &Point3D,
            end_point: &dyn Pass,
        ) -> SketchArc;
        /// Rounds the corner of two curves and shortens both. The points say which ends are meant.
        call add_fillet "addFillet"(
            first_entity: &SketchCurve,
            first_entity_point: &Point3D,
            second_entity: &SketchCurve,
            second_entity_point: &Point3D,
            radius: f64,
        ) -> SketchArc;
        read count "count" -> usize;
        call item "item"(index: usize) -> SketchArc;
    }

    SketchArc: SketchCurve {
        read center_sketch_point "centerSketchPoint" -> SketchPoint;
        read end_sketch_point "endSketchPoint" -> SketchPoint;
        read geometry "geometry" -> Arc3D;
        read start_sketch_point "startSketchPoint" -> SketchPoint;
    }

    SketchCircles: Thing {
        call add_by_center_radius "addByCenterRadius"(center_point: &dyn Pass, radius: f64) -> SketchCircle;
        read count "count" -> usize;
        call item "item"(index: usize) -> SketchCircle;
    }

    SketchCircle: SketchCurve {
        read area "area" -> f64;
        read center_sketch_point "centerSketchPoint" -> SketchPoint;
        read geometry "geometry" -> Circle3D;
        read radius "radius" -> f64;
    }

    SketchFittedSplines: Thing {
        /// A smooth curve through all points of the collection, in their order.
        call add "add"(fit_points: &ObjectCollection) -> SketchFittedSpline;
        read count "count" -> usize;
        call item "item"(index: usize) -> SketchFittedSpline;
    }

    SketchFittedSpline: SketchCurve {
        read geometry "geometry" -> NurbsCurve3D;
        read is_closed "isClosed" -> bool;
        set set_is_closed "isClosed"(is_closed: bool);
    }

    SketchPoints: Thing {
        call add "add"(point: &Point3D) -> SketchPoint;
        read count "count" -> usize;
        call item "item"(index: usize) -> SketchPoint;
    }

    SketchPoint: SketchEntity {
        read geometry "geometry" -> Point3D;
    }
}
