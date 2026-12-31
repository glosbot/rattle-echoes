// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Triangle meshes. The examples lie in the folders of the operations.

mod lattice;
mod mesh_boolean;
mod mesh_cut;
mod mesh_make;
mod mesh_parts;
mod mesh_reduce;
mod mesh_repair;
mod mesh_shell;
mod mesh_to_body;

use crate::{Group, Operation};

pub(crate) const GROUP: Group = Group {
    folder: "meshes",
    name: "Triangle meshes",
    operations: &[
        Operation {
            id: "mesh_make",
            folder: "mesh_make",
            name: "Triangles for a body",
            about: mesh_make::ABOUT,
            built: &["within 0.002 mm, closed", "with a chosen distance, angle or longest side, coarser and finer"],
            missing: &[],
            examples: mesh_make::EXAMPLES,
        },
        Operation {
            id: "mesh_boolean",
            folder: "mesh_boolean",
            name: "Join, cut, intersect meshes",
            about: mesh_boolean::ABOUT,
            built: &["flat facets", "meshes from files that are not clean"],
            missing: &[],
            examples: mesh_boolean::EXAMPLES,
        },
        Operation {
            id: "mesh_cut",
            folder: "mesh_cut",
            name: "Cut a mesh with a plane",
            about: mesh_cut::ABOUT,
            built: &["into two closed meshes", "as outlines"],
            missing: &[],
            examples: mesh_cut::EXAMPLES,
        },
        Operation {
            id: "mesh_to_body",
            folder: "mesh_to_body",
            name: "Make a body of a mesh",
            about: mesh_to_body::ABOUT,
            built: &[
                "one flat face for each triangle, neighbours in one plane merged",
                "planes, cylinders, cones, balls recognised",
                "free surfaces laid over it",
            ],
            missing: &[],
            examples: mesh_to_body::EXAMPLES,
        },
        Operation {
            id: "mesh_repair",
            folder: "mesh_repair",
            name: "Repair a mesh",
            about: mesh_repair::ABOUT,
            built: &["close holes, join points, turn triangles, remove doubles and self-crossings"],
            missing: &[],
            examples: mesh_repair::EXAMPLES,
        },
        Operation {
            id: "mesh_reduce",
            folder: "mesh_reduce",
            name: "Fewer or better triangles",
            about: mesh_reduce::ABOUT,
            built: &["fewer triangles within a tolerance", "even triangles", "smoother surface"],
            missing: &[],
            examples: mesh_reduce::EXAMPLES,
        },
        Operation {
            id: "mesh_parts",
            folder: "mesh_parts",
            name: "Parts and face groups of a mesh",
            about: mesh_parts::ABOUT,
            built: &["separate pieces, groups of faces by angle, remove some"],
            missing: &[],
            examples: mesh_parts::EXAMPLES,
        },
        Operation {
            id: "mesh_shell",
            folder: "mesh_shell",
            name: "Hollow a mesh",
            about: mesh_shell::ABOUT,
            built: &["wall of a given thickness inside or outside a mesh"],
            missing: &[],
            examples: mesh_shell::EXAMPLES,
        },
        Operation {
            id: "lattice",
            folder: "lattice",
            name: "Lattices and volume bodies",
            about: lattice::ABOUT,
            built: &["gyroid and strut lattices, by a function in space, as a mesh"],
            missing: &[],
            examples: lattice::EXAMPLES,
        },
    ],
};
