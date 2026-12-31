// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Other steps of a document. The examples lie in the folders of the operations.

mod base_feature;
mod remove;

use crate::{Group, Operation};

pub(crate) const GROUP: Group = Group {
    folder: "document",
    name: "Other steps of a document",
    operations: &[
        Operation {
            id: "base_feature",
            folder: "base_feature",
            name: "Bodies put in from outside",
            about: base_feature::ABOUT,
            built: &[
                "a body made by a program, put into the design",
                "a step of one's own with its own settings",
                "parts of another design, linked",
            ],
            missing: &[],
            examples: base_feature::EXAMPLES,
        },
        Operation {
            id: "remove",
            folder: "remove",
            name: "Take a body out of the design",
            about: remove::ABOUT,
            built: &["body or component"],
            missing: &[],
            examples: remove::EXAMPLES,
        },
    ],
};
