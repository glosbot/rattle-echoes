// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Flat areas. The examples lie in the folders of the operations.

mod area_boolean;
mod area_hull;
mod area_offset;
mod areas;
mod medial_axis;

use crate::{Group, Operation};

pub(crate) const GROUP: Group = Group {
    folder: "flat_areas",
    name: "Flat areas",
    operations: &[
        Operation {
            id: "areas",
            folder: "areas",
            name: "Areas between curves (profiles)",
            about: areas::ABOUT,
            built: &[
                "lines",
                "arcs and circles",
                "ellipses",
                "splines",
                "holes in areas",
                "several areas as one",
                "curves beside the plane of the sketch",
                "the outline of a flat face as an area",
            ],
            missing: &[],
            examples: areas::EXAMPLES,
        },
        Operation {
            id: "area_boolean",
            folder: "area_boolean",
            name: "Join, cut and intersect flat areas",
            about: area_boolean::ABOUT,
            built: &["outlines of lines, arcs, ellipses, splines"],
            missing: &[],
            examples: area_boolean::EXAMPLES,
        },
        Operation {
            id: "area_offset",
            folder: "area_offset",
            name: "Grow and shrink flat areas",
            about: area_offset::ABOUT,
            built: &["sharp, round and bevelled corners; areas that split or vanish; holes"],
            missing: &[],
            examples: area_offset::EXAMPLES,
        },
        Operation {
            id: "area_hull",
            folder: "area_hull",
            name: "Convex hull and Minkowski sum of flat areas",
            about: area_hull::ABOUT,
            built: &["convex hull of areas", "Minkowski sum of two areas"],
            missing: &[],
            examples: area_hull::EXAMPLES,
        },
        Operation {
            id: "medial_axis",
            folder: "medial_axis",
            name: "Middle line of an area",
            about: medial_axis::ABOUT,
            built: &["all places equally far from two sides (medial axis), straight roof over an outline"],
            missing: &[],
            examples: medial_axis::EXAMPLES,
        },
    ],
};
