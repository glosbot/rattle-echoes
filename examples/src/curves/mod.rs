// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Curves and surfaces themselves. The examples lie in the folders of the operations.

mod approximate;
mod best_plane;
mod crossing;
mod curve_crossing;
mod curve_cut;
mod curve_extend;
mod curve_offset;
mod curve_properties;
mod nearest;
mod nurbs_edit;
mod recognise;
mod surface_convert;
mod surface_edit;
mod surface_measure;
mod tangent_figures;

use crate::{Group, Operation};

pub(crate) const GROUP: Group = Group {
    folder: "curves",
    name: "Curves and surfaces themselves",
    operations: &[
        Operation {
            id: "best_plane",
            folder: "best_plane",
            name: "Plane and middle line of given things",
            about: best_plane::ABOUT,
            built: &[
                "plane that lies best between many points; the plane in which some edges lie",
                "middle line of a body that looks like a pipe",
            ],
            missing: &[],
            examples: best_plane::EXAMPLES,
        },
        Operation {
            id: "nurbs_edit",
            folder: "nurbs_edit",
            name: "Work on NURBS curves and surfaces",
            about: nurbs_edit::ABOUT,
            built: &[
                "points, derivatives, cut, reversed, with more knots, with a higher degree",
                "circles, ellipses, extruded and revolved surfaces as NURBS",
                "take knots out, lower the degree, within a tolerance",
                "several curves into one",
                "into Bezier pieces and back",
                "periodic curves and surfaces as such",
            ],
            missing: &[],
            examples: nurbs_edit::EXAMPLES,
        },
        Operation {
            id: "approximate",
            folder: "approximate",
            name: "Simpler curve near a curve",
            about: approximate::ABOUT,
            built: &[
                "curve near many points, within a tolerance",
                "curve or surface with fewer points, within a tolerance",
                "smoothest curve with given ends",
            ],
            missing: &[],
            examples: approximate::EXAMPLES,
        },
        Operation {
            id: "recognise",
            folder: "recognise",
            name: "Recognise simple shapes",
            about: recognise::ABOUT,
            built: &[
                "two descriptions of one surface",
                "a NURBS curve that is a line, circle or ellipse",
                "a NURBS surface that is a plane, cylinder, cone, ball or ring",
            ],
            missing: &[],
            examples: recognise::EXAMPLES,
        },
        Operation {
            id: "nearest",
            folder: "nearest",
            name: "Nearest points",
            about: nearest::ABOUT,
            built: &[
                "point and curve, point and surface",
                "two curves, curve and surface, two surfaces: all places, exactly",
            ],
            missing: &[],
            examples: nearest::EXAMPLES,
        },
        Operation {
            id: "curve_crossing",
            folder: "curve_crossing",
            name: "Where curves and surfaces cross",
            about: curve_crossing::ABOUT,
            built: &["two curves", "curve and surface", "two surfaces, also where they only touch"],
            missing: &[],
            examples: curve_crossing::EXAMPLES,
        },
        Operation {
            id: "curve_properties",
            folder: "curve_properties",
            name: "Bend, length and direction of curves and surfaces",
            about: curve_properties::ABOUT,
            built: &[
                "point, direction, normal, length",
                "bend of a curve and of a surface (curvature, both main directions)",
                "place at a length along a curve, evenly spaced places",
                "where a curve bends most and least, and its turning points",
            ],
            missing: &[],
            examples: curve_properties::EXAMPLES,
        },
        Operation {
            id: "tangent_figures",
            folder: "tangent_figures",
            name: "Lines and circles that touch others",
            about: tangent_figures::ABOUT,
            built: &[
                "lines touching two curves",
                "circles touching two or three curves, with a radius or a centre on a curve; all answers",
                "curves on which the centres of all touching circles lie",
            ],
            missing: &[],
            examples: tangent_figures::EXAMPLES,
        },
        Operation {
            id: "crossing",
            folder: "crossing",
            name: "Where curves and surfaces meet",
            about: crossing::ABOUT,
            built: &["all points where two curves, or a curve and a surface meet"],
            missing: &[],
            examples: crossing::EXAMPLES,
        },
        Operation {
            id: "curve_offset",
            folder: "curve_offset",
            name: "Curve beside a curve",
            about: curve_offset::ABOUT,
            built: &["beside a curve, in a plane and in space"],
            missing: &[],
            examples: curve_offset::EXAMPLES,
        },
        Operation {
            id: "curve_extend",
            folder: "curve_extend",
            name: "Curve made longer",
            about: curve_extend::ABOUT,
            built: &["straight, round, as it bends, up to a point"],
            missing: &[],
            examples: curve_extend::EXAMPLES,
        },
        Operation {
            id: "curve_cut",
            folder: "curve_cut",
            name: "Curve cut, turned around, begun elsewhere",
            about: curve_cut::ABOUT,
            built: &["at places along it, a range, turned around, begun elsewhere"],
            missing: &[],
            examples: curve_cut::EXAMPLES,
        },
        Operation {
            id: "surface_edit",
            folder: "surface_edit",
            name: "Spline surface cut, refined, extended, shifted",
            about: surface_edit::ABOUT,
            built: &[
                "cut to a range, split",
                "raise the degree",
                "insert knots",
                "swap or reverse the directions",
                "extend",
                "offset, exact",
                "offset, fitted within a distance",
            ],
            missing: &[],
            examples: surface_edit::EXAMPLES,
        },
        Operation {
            id: "surface_convert",
            folder: "surface_convert",
            name: "Surface as a spline and as Bezier patches",
            about: surface_convert::ABOUT,
            built: &["Bezier patches and back", "cylinder, cone, ball and ring as a spline"],
            missing: &[],
            examples: surface_convert::EXAMPLES,
        },
        Operation {
            id: "surface_measure",
            folder: "surface_measure",
            name: "Bends of a surface",
            about: surface_measure::ABOUT,
            built: &["curvature at a point"],
            missing: &[],
            examples: surface_measure::EXAMPLES,
        },
    ],
};
