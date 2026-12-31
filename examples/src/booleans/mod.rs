// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Joining and cutting. The examples lie in the folders of the operations.

mod boolean;
mod contact;
mod general_fuse;
mod periodic;
mod section_curve;
mod split_body;
mod split_face;

use crate::{Group, Operation};

pub(crate) const GROUP: Group = Group {
    folder: "booleans",
    name: "Joining and cutting",
    operations: &[
        Operation {
            id: "boolean",
            folder: "boolean",
            name: "Join, cut, intersect",
            about: boolean::ABOUT,
            built: &[
                "join, flat faces",
                "cut, flat faces",
                "intersect, flat faces",
                "join, round faces",
                "cut, round faces",
                "intersect, round faces",
                "join, spline faces",
                "cut, spline faces",
                "intersect, spline faces",
                "faces that lie on each other",
                "round faces that touch or share a surface",
                "many tools at once",
                "tool that is kept",
                "hollow bodies, bodies that fall apart",
                "slivers thinner than about 0.00001 mm in single places",
                "surface bodies with each other and with solids",
                "join, two or many bodies",
                "cut, by one or many bodies",
                "intersect, two or many bodies",
                "cut, several bodies at once",
                "nearness given by the user",
                "which face came from which",
                "bodies that touch in a line or a point",
            ],
            missing: &[],
            examples: boolean::EXAMPLES,
        },
        Operation {
            id: "split_body",
            folder: "split_body",
            name: "Divide a body",
            about: split_body::ABOUT,
            built: &[
                "by a plane",
                "by a surface that reaches through",
                "by a solid",
                "by a surface that ends inside and is made longer",
                "a surface body by a plane or another surface",
                "by several surfaces that divide it only together",
            ],
            missing: &[],
            examples: split_body::EXAMPLES,
        },
        Operation {
            id: "split_face",
            folder: "split_face",
            name: "Divide faces",
            about: split_face::ABOUT,
            built: &[
                "along a curve on the face",
                "by a plane, a surface or a sketch thrown onto it",
                "along the silhouette seen from a direction",
            ],
            missing: &[],
            examples: split_face::EXAMPLES,
        },
        Operation {
            id: "section_curve",
            folder: "section_curve",
            name: "Curve in which two bodies cross",
            about: section_curve::ABOUT,
            built: &[
                "of two surfaces, a curve and a surface, two curves",
                "of two whole bodies, as chains of exact curves",
                "plane through a body, as flat areas with holes",
            ],
            missing: &[],
            examples: section_curve::EXAMPLES,
        },
        Operation {
            id: "contact",
            folder: "contact",
            name: "Where two bodies touch",
            about: contact::ABOUT,
            built: &["common part of their faces, as a surface"],
            missing: &[],
            examples: contact::EXAMPLES,
        },
        Operation {
            id: "general_fuse",
            folder: "general_fuse",
            name: "All pieces that several bodies divide each other into",
            about: general_fuse::ABOUT,
            built: &[
                "every cell between bodies, to pick some of them",
                "closed rooms between surfaces and planes become solids (boundary fill)",
                "two materials with a wall between them",
                "curves divided by solids, surface bodies and each other",
            ],
            missing: &[],
            examples: general_fuse::EXAMPLES,
        },
        Operation {
            id: "periodic",
            folder: "periodic",
            name: "Bodies that repeat or share their faces",
            about: periodic::ABOUT,
            built: &["cut so that copies fit without a gap", "neighbours that share one common face, for simulation"],
            missing: &[],
            examples: periodic::EXAMPLES,
        },
    ],
};
