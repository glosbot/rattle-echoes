// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Rules and dimensions of a sketch.

use crate::calls::*;

classes! {
    GeometricConstraintList: Thing {
        read count "count" -> usize;
        call item "item"(index: usize) -> GeometricConstraint;
    }

    PerpendicularConstraint: GeometricConstraint {}

    /// The rules that hold the curves of a sketch together. The solver moves the curves until all are met.
    GeometricConstraints: Thing {
        call add_coincident "addCoincident"(point: &SketchPoint, entity: &SketchEntity) -> CoincidentConstraint;
        call add_concentric "addConcentric"(
            entity_one: &SketchCurve,
            entity_two: &SketchCurve,
        ) -> ConcentricConstraint;
        call add_equal "addEqual"(curve_one: &SketchCurve, curve_two: &SketchCurve) -> EqualConstraint;
        call add_horizontal "addHorizontal"(line: &SketchLine) -> HorizontalConstraint;
        call add_horizontal_points "addHorizontalPoints"(
            point_one: &SketchPoint,
            point_two: &SketchPoint,
        ) -> HorizontalPointsConstraint;
        call add_mid_point "addMidPoint"(point: &SketchPoint, mid_point_curve: &SketchCurve) -> MidPointConstraint;
        call add_parallel "addParallel"(line_one: &SketchLine, line_two: &SketchLine) -> ParallelConstraint;
        call add_perpendicular "addPerpendicular"(
            line_one: &SketchLine,
            line_two: &SketchLine,
        ) -> PerpendicularConstraint;
        call add_symmetry "addSymmetry"(
            entity_one: &SketchEntity,
            entity_two: &SketchEntity,
            symmetry_line: &SketchLine,
        ) -> SymmetryConstraint;
        call add_tangent "addTangent"(curve_one: &SketchCurve, curve_two: &SketchCurve) -> TangentConstraint;
        call add_vertical "addVertical"(line: &SketchLine) -> VerticalConstraint;
        call add_vertical_points "addVerticalPoints"(
            point_one: &SketchPoint,
            point_two: &SketchPoint,
        ) -> VerticalPointsConstraint;
    }

    VerticalPointsConstraint: GeometricConstraint {}

    VerticalConstraint: GeometricConstraint {}

    TangentConstraint: GeometricConstraint {}

    SymmetryConstraint: GeometricConstraint {}

    ParallelConstraint: GeometricConstraint {}

    MidPointConstraint: GeometricConstraint {}

    HorizontalPointsConstraint: GeometricConstraint {}

    HorizontalConstraint: GeometricConstraint {}

    EqualConstraint: GeometricConstraint {}

    ConcentricConstraint: GeometricConstraint {}

    CoincidentConstraint: GeometricConstraint {}

    GeometricConstraint: Thing {
        call delete_me "deleteMe"() -> bool;
    }

    /// The measures of a sketch.
    SketchDimensions: Thing {
        call add_angular_dimension "addAngularDimension"(
            line_one: &SketchLine,
            line_two: &SketchLine,
            text_point: &Point3D,
        ) -> SketchAngularDimension;
        /// `add_diameter_dimension` with the last argument, which says whether the measure drives the circle.
        call add_diameter "addDiameterDimension"(
            entity: &SketchCurve,
            text_point: &Point3D,
            is_driving: bool,
        ) -> SketchDiameterDimension;
        call add_diameter_dimension "addDiameterDimension"(
            entity: &SketchCurve,
            text_point: &Point3D,
        ) -> SketchDiameterDimension;
        /// `add_distance_dimension` with the last argument, which says whether the measure drives the points.
        call add_distance "addDistanceDimension"(
            point_one: &SketchPoint,
            point_two: &SketchPoint,
            orientation: DimensionOrientations,
            text_point: &Point3D,
            is_driving: bool,
        ) -> SketchLinearDimension;
        call add_distance_dimension "addDistanceDimension"(
            point_one: &SketchPoint,
            point_two: &SketchPoint,
            orientation: DimensionOrientations,
            text_point: &Point3D,
        ) -> SketchLinearDimension;
        call add_radial_dimension "addRadialDimension"(
            entity: &SketchCurve,
            text_point: &Point3D,
        ) -> SketchRadialDimension;
    }

    SketchRadialDimension: SketchDimension {}

    SketchLinearDimension: SketchDimension {}

    SketchDiameterDimension: SketchDimension {}

    SketchAngularDimension: SketchDimension {}

    SketchDimension: Thing {
        /// `parameter`, or None in a design without a history.
        read driving_parameter "parameter" -> Option<ModelParameter>;
        /// False when it only shows what came out.
        read is_driving "isDriving" -> bool;
        set set_is_driving "isDriving"(is_driving: bool);
        read parameter "parameter" -> ModelParameter;
    }
}
