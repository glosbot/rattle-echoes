// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Sketch: curves. The examples lie in the folders of the operations.

mod arc;
mod blend_curve;
mod circle;
mod conic;
mod control_spline;
mod curve_on_surface;
mod ellipse;
mod fitted_spline;
mod helix;
mod import_svg;
mod line;
mod point;
mod polygon;
mod rectangle;
mod slot;
mod text;

use crate::{Group, Operation};

pub(crate) const GROUP: Group = Group {
    folder: "sketch_curves",
    name: "Sketch: curves",
    operations: &[
        Operation {
            id: "point",
            folder: "point",
            name: "Point",
            about: point::ABOUT,
            built: &["in the plane"],
            missing: &[],
            examples: point::EXAMPLES,
        },
        Operation {
            id: "line",
            folder: "line",
            name: "Line",
            about: line::ABOUT,
            built: &["between two points", "in space, off the plane", "by its middle and one end"],
            missing: &[],
            examples: line::EXAMPLES,
        },
        Operation {
            id: "rectangle",
            folder: "rectangle",
            name: "Rectangle",
            about: rectangle::ABOUT,
            built: &["by two corners", "by three corners, turned", "by its middle"],
            missing: &[],
            examples: rectangle::EXAMPLES,
        },
        Operation {
            id: "polygon",
            folder: "polygon",
            name: "Regular polygon",
            about: polygon::ABOUT,
            built: &["around or inside a circle, any number of sides", "by one side"],
            missing: &[],
            examples: polygon::EXAMPLES,
        },
        Operation {
            id: "slot",
            folder: "slot",
            name: "Slot",
            about: slot::ABOUT,
            built: &[
                "straight: by the centres, by the middle, by the whole length",
                "bent along an arc: by three points, by the centre",
            ],
            missing: &[],
            examples: slot::EXAMPLES,
        },
        Operation {
            id: "circle",
            folder: "circle",
            name: "Circle",
            about: circle::ABOUT,
            built: &[
                "by centre and radius",
                "through two points, through three points",
                "touching two curves with a given radius",
                "touching three curves (lines, circles, splines)",
                "circle, arc and ellipse through points",
            ],
            missing: &[],
            examples: circle::EXAMPLES,
        },
        Operation {
            id: "arc",
            folder: "arc",
            name: "Arc",
            about: arc::ABOUT,
            built: &[
                "by centre, start and angle",
                "through three points",
                "off the plane of the sketch",
                "by centre, start and end",
                "going on from a curve without a corner",
            ],
            missing: &[],
            examples: arc::EXAMPLES,
        },
        Operation {
            id: "ellipse",
            folder: "ellipse",
            name: "Ellipse",
            about: ellipse::ABOUT,
            built: &["whole", "a piece by angles, a piece by its ends"],
            missing: &[],
            examples: ellipse::EXAMPLES,
        },
        Operation {
            id: "conic",
            folder: "conic",
            name: "Conic arc (parabola, hyperbola, by rho)",
            about: conic::ABOUT,
            built: &[
                "by two ends, their tangents and a fullness (rho)",
                "parabola and hyperbola as curves of their own",
                "by its fullness: ellipse, parabola, hyperbola",
            ],
            missing: &[],
            examples: conic::EXAMPLES,
        },
        Operation {
            id: "fitted_spline",
            folder: "fitted_spline",
            name: "Spline through points",
            about: fitted_spline::ABOUT,
            built: &[
                "open, ends free",
                "closed",
                "with a given direction at an end",
                "closed with a given direction",
                "with a given curvature at an end",
                "open with directions at any point",
            ],
            missing: &[],
            examples: fitted_spline::EXAMPLES,
        },
        Operation {
            id: "control_spline",
            folder: "control_spline",
            name: "Spline pulled by its points",
            about: control_spline::ABOUT,
            built: &[
                "degree 3 and 5, open",
                "an exact NURBS curve put into a sketch",
                "as a sketch curve whose length and nearest point can be asked by a program",
            ],
            missing: &[],
            examples: control_spline::EXAMPLES,
        },
        Operation {
            id: "blend_curve",
            folder: "blend_curve",
            name: "Curve that joins two curves smoothly",
            about: blend_curve::ABOUT,
            built: &["same direction at both ends (G1)", "same bend at both ends (G2)"],
            missing: &[],
            examples: blend_curve::EXAMPLES,
        },
        Operation {
            id: "helix",
            folder: "helix",
            name: "Helix and spiral",
            about: helix::ABOUT,
            built: &[
                "helix on a cylinder: pitch and turns, left and right handed",
                "helix on a cone, with a pitch that changes",
                "flat spiral",
            ],
            missing: &[],
            examples: helix::EXAMPLES,
        },
        Operation {
            id: "curve_on_surface",
            folder: "curve_on_surface",
            name: "Curves on a face",
            about: curve_on_surface::ABOUT,
            built: &[
                "drawn in the parameters of the surface",
                "line of constant parameter through a point of a face, linked to it",
            ],
            missing: &[],
            examples: curve_on_surface::EXAMPLES,
        },
        Operation {
            id: "text",
            folder: "text",
            name: "Letters",
            about: text::ABOUT,
            built: &[
                "in a box: left, centre, right; top, middle, bottom; several lines",
                "along an arc or a line",
                "bold and italic fonts, spacing",
                "along a spline or an ellipse",
                "underlined, stretched to the length of the path, mirrored along a path",
                "right to left and joined scripts",
                "along lines and around corners",
                "ligatures, pairs and accents",
                "in a frame, aligned, long words broken",
                "beside a point, several lines, tabs",
                "bold, slanted and narrow by computation",
                "lines under and through",
                "letters below each other",
                "fonts of every kind",
                "raised from flat and round faces or cut into them",
                "bent around a cylinder or cone",
            ],
            missing: &[],
            examples: text::EXAMPLES,
        },
        Operation {
            id: "import_svg",
            folder: "import_svg",
            name: "Drawing from a file",
            about: import_svg::ABOUT,
            built: &["SVG paths as sketch curves", "DXF lines, arcs, polylines, splines as sketch curves"],
            missing: &[],
            examples: import_svg::EXAMPLES,
        },
    ],
};
