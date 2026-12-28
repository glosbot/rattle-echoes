// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Sheet metal. The examples lie in the folders of the operations.

use crate::{Group, Operation};

pub(crate) const GROUP: Group = Group {
    folder: "sheet_metal",
    name: "Sheet metal",
    operations: &[
        Operation {
            id: "flange",
            folder: "flange",
            name: "Flanges",
            about: "",
            built: &[],
            missing: &[
                "flat sheet from an outline",
                "along an open line with bends (contour flange)",
                "at an edge, with angle, height, relief and corner",
            ],
            examples: &[],
        },
        Operation {
            id: "lofted_flange",
            folder: "lofted_flange",
            name: "Sheet between two outlines",
            about: "",
            built: &[],
            missing: &["bent or folded in facets"],
            examples: &[],
        },
        Operation {
            id: "hem",
            folder: "hem",
            name: "Hem",
            about: "",
            built: &[],
            missing: &["flat, open, rolled, teardrop, rope, double"],
            examples: &[],
        },
        Operation {
            id: "fold",
            folder: "fold",
            name: "Fold and unfold",
            about: "",
            built: &[],
            missing: &[
                "bend along a line",
                "unfold with K factor, fold back",
                "flat pattern with bend lines",
                "join two sheets by a bend; marks for a press brake",
            ],
            examples: &[],
        },
        Operation {
            id: "sheet_corner",
            folder: "sheet_corner",
            name: "Corners and rips",
            about: "",
            built: &[],
            missing: &[
                "close or overlap a corner",
                "rip along an edge, a face or between two points",
                "round and bevel corners of the sheet",
            ],
            examples: &[],
        },
    ],
};
