// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Triangle meshes. The examples lie in the folders of the operations.

mod mesh_boolean;
mod mesh_cut;
mod mesh_make;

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
            built: &["within 0.002 mm, closed"],
            missing: &["with a chosen distance, angle or longest side, coarser and finer"],
            examples: mesh_make::EXAMPLES,
        },
        Operation {
            id: "mesh_boolean",
            folder: "mesh_boolean",
            name: "Join, cut, intersect meshes",
            about: mesh_boolean::ABOUT,
            built: &["flat facets"],
            missing: &["meshes from files that are not clean"],
            examples: mesh_boolean::EXAMPLES,
        },
        Operation {
            id: "mesh_cut",
            folder: "mesh_cut",
            name: "Cut a mesh with a plane",
            about: mesh_cut::ABOUT,
            built: &["into two closed meshes"],
            missing: &["as outlines"],
            examples: mesh_cut::EXAMPLES,
        },
        Operation {
            id: "mesh_to_body",
            folder: "mesh_to_body",
            name: "Make a body of a mesh",
            about: "",
            built: &[],
            missing: &[
                "one flat face for each triangle, neighbours in one plane merged",
                "planes, cylinders, cones, balls recognised",
                "free surfaces laid over it",
            ],
            examples: &[],
        },
        Operation {
            id: "mesh_repair",
            folder: "mesh_repair",
            name: "Repair a mesh",
            about: "",
            built: &[],
            missing: &["close holes, join points, turn triangles, remove doubles and self-crossings"],
            examples: &[],
        },
        Operation {
            id: "mesh_reduce",
            folder: "mesh_reduce",
            name: "Fewer or better triangles",
            about: "",
            built: &[],
            missing: &["fewer triangles within a tolerance", "even triangles", "smoother surface"],
            examples: &[],
        },
        Operation {
            id: "mesh_parts",
            folder: "mesh_parts",
            name: "Parts and face groups of a mesh",
            about: "",
            built: &[],
            missing: &["separate pieces, groups of faces by angle, remove some"],
            examples: &[],
        },
        Operation {
            id: "mesh_shell",
            folder: "mesh_shell",
            name: "Hollow a mesh",
            about: "",
            built: &[],
            missing: &["wall of a given thickness inside or outside a mesh"],
            examples: &[],
        },
        Operation {
            id: "lattice",
            folder: "lattice",
            name: "Lattices and volume bodies",
            about: "",
            built: &[],
            missing: &["gyroid and strut lattices, by a function in space, as a mesh"],
            examples: &[],
        },
    ],
};
