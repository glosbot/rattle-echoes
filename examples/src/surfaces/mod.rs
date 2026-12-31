// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Surfaces. The examples lie in the folders of the operations.

mod extend;
mod patch;
mod reverse;
mod ruled;
mod stitch;
mod surface_offset;
mod surface_through;
mod thicken;
mod trim_surface;

use crate::{Group, Operation};

pub(crate) const GROUP: Group = Group {
    folder: "surfaces",
    name: "Surfaces",
    operations: &[
        Operation {
            id: "patch",
            folder: "patch",
            name: "Close a border with a surface",
            about: patch::ABOUT,
            built: &[
                "flat border, any outline",
                "three or four bent sides",
                "any number of sides, smooth, touching the neighbours (G0, G1, G2)",
                "also through given points and curves inside",
                "three or four sides in no plane",
                "a free border of a surface body, going on from it",
            ],
            missing: &[],
            examples: patch::EXAMPLES,
        },
        Operation {
            id: "ruled",
            folder: "ruled",
            name: "Ruled surface",
            about: ruled::ABOUT,
            built: &["between two curves", "from an edge: along its face, square to it, in a direction, at an angle"],
            missing: &[],
            examples: ruled::EXAMPLES,
        },
        Operation {
            id: "surface_offset",
            folder: "surface_offset",
            name: "Surface at a distance",
            about: surface_offset::ABOUT,
            built: &[
                "flat and round faces, several that meet",
                "spline faces",
                "borders that come to a sharp edge at a slant",
            ],
            missing: &[],
            examples: surface_offset::EXAMPLES,
        },
        Operation {
            id: "thicken",
            folder: "thicken",
            name: "Thicken a surface to a solid",
            about: thicken::ABOUT,
            built: &["one side, both sides", "closed or open sheets of several free faces with sharp folds"],
            missing: &[],
            examples: thicken::EXAMPLES,
        },
        Operation {
            id: "extend",
            folder: "extend",
            name: "Make a surface larger",
            about: extend::ABOUT,
            built: &["in its own shape, or straight on", "up to a given face"],
            missing: &[],
            examples: extend::EXAMPLES,
        },
        Operation {
            id: "trim_surface",
            folder: "trim_surface",
            name: "Trim and untrim a surface",
            about: trim_surface::ABOUT,
            built: &[
                "trim by a plane, a surface, a body or a sketch, and pick the pieces",
                "take away holes and outer borders (untrim)",
                "cut by several solids, together or in turn",
            ],
            missing: &[],
            examples: trim_surface::EXAMPLES,
        },
        Operation {
            id: "stitch",
            folder: "stitch",
            name: "Sew surfaces together and take them apart",
            about: stitch::ABOUT,
            built: &[
                "to a closed solid, within a limit",
                "to an open surface body",
                "single faces out of a body (unstitch)",
            ],
            missing: &[],
            examples: stitch::EXAMPLES,
        },
        Operation {
            id: "reverse",
            folder: "reverse",
            name: "Turn a surface around",
            about: reverse::ABOUT,
            built: &["the other side becomes the front"],
            missing: &[],
            examples: reverse::EXAMPLES,
        },
        Operation {
            id: "surface_through",
            folder: "surface_through",
            name: "Surface through points or curves",
            about: surface_through::ABOUT,
            built: &[
                "through a grid of points, open or closed",
                "near a function",
                "through a net of curves (Gordon)",
                "near points without an order, within a tolerance",
            ],
            missing: &[],
            examples: surface_through::EXAMPLES,
        },
    ],
};
