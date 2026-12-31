// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Sketch: changing curves. The examples lie in the folders of the operations.

mod project_to_surface;
mod sketch_auto;
mod sketch_chamfer;
mod sketch_fillet;
mod sketch_offset;
mod sketch_pattern;
mod sketch_project;
mod sketch_shift;
mod sketch_trim;
mod spun_profile;

use crate::{Group, Operation};

pub(crate) const GROUP: Group = Group {
    folder: "sketch_changes",
    name: "Sketch: changing curves",
    operations: &[
        Operation {
            id: "sketch_fillet",
            folder: "sketch_fillet",
            name: "Round a corner of a sketch",
            about: sketch_fillet::ABOUT,
            built: &["line and line", "line and arc, arc and arc", "beside ellipses and splines"],
            missing: &[],
            examples: sketch_fillet::EXAMPLES,
        },
        Operation {
            id: "sketch_chamfer",
            folder: "sketch_chamfer",
            name: "Bevel a corner of a sketch",
            about: sketch_chamfer::ABOUT,
            built: &["by one or two distances, by distance and angle"],
            missing: &[],
            examples: sketch_chamfer::EXAMPLES,
        },
        Operation {
            id: "sketch_trim",
            folder: "sketch_trim",
            name: "Trim, extend and break curves",
            about: sketch_trim::ABOUT,
            built: &[
                "trim a piece up to its neighbours: all kinds of curves",
                "extend to the next curve or to a point",
                "break at crossings, split at a point",
                "join two curves",
            ],
            missing: &[],
            examples: sketch_trim::EXAMPLES,
        },
        Operation {
            id: "sketch_offset",
            folder: "sketch_offset",
            name: "Curves at a distance",
            about: sketch_offset::ABOUT,
            built: &[
                "closed outline of lines, arcs and circles, sharp corners",
                "open run of lines and arcs",
                "ellipses and splines",
                "where the outline falls apart or nothing is left",
                "where a side vanishes beside an arc, in an open run or opposite another",
                "round corners",
                "to both sides at once",
                "sharp corners",
                "corners that are cut",
                "slot around a curve with flat, round and square ends",
            ],
            missing: &[],
            examples: sketch_offset::EXAMPLES,
        },
        Operation {
            id: "sketch_shift",
            folder: "sketch_shift",
            name: "Move, copy, turn and scale curves",
            about: sketch_shift::ABOUT,
            built: &["turn and shift", "copy", "scale", "mirror"],
            missing: &[],
            examples: sketch_shift::EXAMPLES,
        },
        Operation {
            id: "sketch_pattern",
            folder: "sketch_pattern",
            name: "Mirror and patterns in a sketch",
            about: sketch_pattern::ABOUT,
            built: &["mirror of curves at a line, linked", "rectangular pattern, linked", "circular pattern, linked"],
            missing: &[],
            examples: sketch_pattern::EXAMPLES,
        },
        Operation {
            id: "sketch_project",
            folder: "sketch_project",
            name: "Edges and faces as sketch curves",
            about: sketch_project::ABOUT,
            built: &[
                "the outline of the face on which the sketch lies",
                "project an edge onto the plane: lines, circles level and slanted, ellipses, splines",
                "project a whole face or body, with its silhouette",
                "cut of the sketch plane through a body",
                "take a curve of the body into the sketch as it lies in space",
            ],
            missing: &[],
            examples: sketch_project::EXAMPLES,
        },
        Operation {
            id: "project_to_surface",
            folder: "project_to_surface",
            name: "Curves of a sketch thrown onto a face",
            about: project_to_surface::ABOUT,
            built: &["along a direction", "to the nearest point", "wrapped around a cylinder or a cone"],
            missing: &[],
            examples: project_to_surface::EXAMPLES,
        },
        Operation {
            id: "spun_profile",
            folder: "spun_profile",
            name: "Outline of a body turned around an axis",
            about: spun_profile::ABOUT,
            built: &["largest outline of a turned body, for lathes"],
            missing: &[],
            examples: spun_profile::EXAMPLES,
        },
        Operation {
            id: "sketch_auto",
            folder: "sketch_auto",
            name: "Find constraints by itself",
            about: sketch_auto::ABOUT,
            built: &["proposes constraints and dimensions that fix a drawn sketch"],
            missing: &[],
            examples: sketch_auto::EXAMPLES,
        },
    ],
};
