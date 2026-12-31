// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Sheet metal. The examples lie in the folders of the operations.

mod flange;
mod fold;
mod hem;
mod lofted_flange;
mod sheet_corner;
mod sheet_form;

use crate::{Group, Operation};

pub(crate) const GROUP: Group = Group {
    folder: "sheet_metal",
    name: "Sheet metal",
    operations: &[
        Operation {
            id: "flange",
            folder: "flange",
            name: "Flanges",
            about: flange::ABOUT,
            built: &[
                "flat sheet from an outline",
                "along an open line with bends (contour flange)",
                "at an edge, with angle, height, relief and corner",
            ],
            missing: &[],
            examples: flange::EXAMPLES,
        },
        Operation {
            id: "lofted_flange",
            folder: "lofted_flange",
            name: "Sheet between two outlines",
            about: lofted_flange::ABOUT,
            built: &["bent or folded in facets"],
            missing: &[],
            examples: lofted_flange::EXAMPLES,
        },
        Operation {
            id: "hem",
            folder: "hem",
            name: "Hem",
            about: hem::ABOUT,
            built: &["flat, open, rolled, teardrop, rope, double"],
            missing: &[],
            examples: hem::EXAMPLES,
        },
        Operation {
            id: "fold",
            folder: "fold",
            name: "Fold and unfold",
            about: fold::ABOUT,
            built: &[
                "bend along a line",
                "unfold with K factor, fold back",
                "flat pattern with bend lines",
                "join two sheets by a bend; marks for a press brake",
                "solid of even thickness to sheet metal",
            ],
            missing: &[],
            examples: fold::EXAMPLES,
        },
        Operation {
            id: "sheet_corner",
            folder: "sheet_corner",
            name: "Corners and rips",
            about: sheet_corner::ABOUT,
            built: &[
                "close or overlap a corner",
                "rip along an edge, a face or between two points",
                "round and bevel corners of the sheet",
            ],
            missing: &[],
            examples: sheet_corner::EXAMPLES,
        },
        Operation {
            id: "sheet_form",
            folder: "sheet_form",
            name: "Punches and pressed forms",
            about: sheet_form::ABOUT,
            built: &["louvre, bead, dome, bridge, dimple, collar", "punches, one by one and in rows"],
            missing: &[],
            examples: sheet_form::EXAMPLES,
        },
    ],
};
