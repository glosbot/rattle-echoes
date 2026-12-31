// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Free forms by hand. The examples lie in the folders of the operations.

mod tspline;

use crate::{Group, Operation};

pub(crate) const GROUP: Group = Group {
    folder: "free_forms",
    name: "Free forms by hand",
    operations: &[Operation {
        id: "tspline",
        folder: "tspline",
        name: "Sculpted bodies",
        about: tspline::ABOUT,
        built: &[
            "control cage with smooth surface (subdivision): start shapes, pull, divide, crease, mirror",
            "as an exact body of spline faces",
        ],
        missing: &[],
        examples: tspline::EXAMPLES,
    }],
};
