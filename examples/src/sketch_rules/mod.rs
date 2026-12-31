// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Sketch: rules and dimensions. The examples lie in the folders of the operations.

mod constraints;
mod dimensions;
mod sketch_solve;

use crate::{Group, Operation};

pub(crate) const GROUP: Group = Group {
    folder: "sketch_rules",
    name: "Sketch: rules and dimensions",
    operations: &[
        Operation {
            id: "constraints",
            folder: "constraints",
            name: "Rules between curves",
            about: constraints::ABOUT,
            built: &[
                "coincident",
                "collinear",
                "concentric",
                "equal",
                "horizontal, vertical",
                "points level or upright to each other",
                "middle of a line",
                "parallel, perpendicular",
                "tangent: line, circle, arc",
                "tangent: a spline at its end",
                "smooth (same bend) between splines",
                "symmetric to a line",
                "polygon",
                "offset, one or two sides",
                "rectangular and circular pattern",
                "fixed in place",
                "a point on a spline",
                "a circle tangent to an ellipse or a spline between its ends",
                "to a face: point on a face, line on a plane, line parallel to a plane, square to a face",
                "a line tangent to an ellipse or a spline",
                "middle of a line, an arc, a piece of an ellipse or a spline",
                "smooth: equal curvature",
                "symmetric: splines and ellipses",
                "symmetric: an outline with a hole",
                "same length of any two curves",
                "points at one distance from a curve",
                "perpendicular to an ellipse or a spline",
                "parallel, perpendicular, horizontal, vertical, collinear",
                "concentric, with a gap",
                "turned copy",
                "row of copies",
                "grid of copies",
                "ring of copies",
                "offset of lines and arcs",
            ],
            missing: &[],
            examples: constraints::EXAMPLES,
        },
        Operation {
            id: "dimensions",
            folder: "dimensions",
            name: "Dimensions in a sketch",
            about: dimensions::ABOUT,
            built: &[
                "distance: along, horizontal, vertical",
                "distance from a line",
                "angle",
                "radius, diameter",
                "the two radii of an ellipse",
                "gap between circles, distance to a tangent, diameter across an axis, distance of an offset",
                "only measuring (driven)",
                "from a point or a line to a face",
                "length of any curve",
                "shortest distance to a curve",
                "longest distance to a curve",
                "distance along any direction",
                "angle at a corner",
                "diameter across an axis",
            ],
            missing: &[],
            examples: dimensions::EXAMPLES,
        },
        Operation {
            id: "sketch_solve",
            folder: "sketch_solve",
            name: "Solving",
            about: sketch_solve::ABOUT,
            built: &[
                "points move as little as possible until all rules hold",
                "says what is free, said twice or contradictory",
            ],
            missing: &[],
            examples: sketch_solve::EXAMPLES,
        },
    ],
};
