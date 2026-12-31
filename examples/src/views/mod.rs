// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Views and drawings. The examples lie in the folders of the operations.

mod hidden_lines;
mod section_view;
mod silhouette;
mod wire_projection;

use crate::{Group, Operation};

pub(crate) const GROUP: Group = Group {
    folder: "views",
    name: "Views and drawings",
    operations: &[
        Operation {
            id: "hidden_lines",
            folder: "hidden_lines",
            name: "View with hidden lines",
            about: hidden_lines::ABOUT,
            built: &[
                "visible and hidden edges of a body from any direction, as exact curves",
                "outlines of round faces (silhouettes)",
                "quick version on triangles",
                "sections with hatching: whole, half, stepped, turned, broken out",
            ],
            missing: &[],
            examples: hidden_lines::EXAMPLES,
        },
        Operation {
            id: "silhouette",
            folder: "silhouette",
            name: "Outline seen from a direction",
            about: silhouette::ABOUT,
            built: &[
                "the curves on round and free faces where the look only touches them",
                "the shadow of a body as a flat area",
            ],
            missing: &[],
            examples: silhouette::EXAMPLES,
        },
        Operation {
            id: "section_view",
            folder: "section_view",
            name: "Section through a body",
            about: section_view::ABOUT,
            built: &["flat areas with holes where a plane cuts bodies, exact curves"],
            missing: &[],
            examples: section_view::EXAMPLES,
        },
        Operation {
            id: "wire_projection",
            folder: "wire_projection",
            name: "Throw a curve onto a body",
            about: wire_projection::ABOUT,
            built: &["along a direction or from a point, onto all faces that are met", "square to the faces"],
            missing: &[],
            examples: wire_projection::EXAMPLES,
        },
    ],
};
