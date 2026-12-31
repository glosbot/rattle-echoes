// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Patterns and places. The examples lie in the folders of the operations.

mod arrange;
mod construction;
mod mirror;
mod move_body;
mod pattern_circle;
mod pattern_path;
mod pattern_places;
mod pattern_row;
mod scale;

use crate::{Group, Operation};

pub(crate) const GROUP: Group = Group {
    folder: "patterns",
    name: "Patterns and places",
    operations: &[
        Operation {
            id: "pattern_row",
            folder: "pattern_row",
            name: "Pattern in rows",
            about: pattern_row::ABOUT,
            built: &[
                "one direction",
                "two directions",
                "symmetric, odd number",
                "symmetric, even number",
                "single copies left out",
                "of features and of faces instead of bodies",
                "two directions at any angle",
                "three directions in space",
                "by total length",
            ],
            missing: &[],
            examples: pattern_row::EXAMPLES,
        },
        Operation {
            id: "pattern_circle",
            folder: "pattern_circle",
            name: "Pattern around an axis",
            about: pattern_circle::ABOUT,
            built: &[
                "full turn, part of a turn, symmetric",
                "copies that keep their direction",
                "of features and of faces instead of bodies",
                "full turn",
                "part of a turn, one side",
                "part of a turn, symmetric",
                "on a staircase",
            ],
            missing: &[],
            examples: pattern_circle::EXAMPLES,
        },
        Operation {
            id: "pattern_path",
            folder: "pattern_path",
            name: "Pattern along a path",
            about: pattern_path::ABOUT,
            built: &["along a curve or a chain of edges, turning with it or not"],
            missing: &[],
            examples: pattern_path::EXAMPLES,
        },
        Operation {
            id: "mirror",
            folder: "mirror",
            name: "Mirror",
            about: mirror::ABOUT,
            built: &["bodies at a plane", "features and faces", "joined to the original in one step", "bodies"],
            missing: &[],
            examples: mirror::EXAMPLES,
        },
        Operation {
            id: "move",
            folder: "move_body",
            name: "Move and turn",
            about: move_body::ABOUT,
            built: &[
                "by a matrix, around an axis",
                "copy",
                "from point to point, two points on two points, align faces",
                "surface bodies: move, turn, mirror, scale, repeat",
            ],
            missing: &[],
            examples: move_body::EXAMPLES,
        },
        Operation {
            id: "scale",
            folder: "scale",
            name: "Scale",
            about: scale::ABOUT,
            built: &[
                "evenly, smaller, or up to 1.25 times as large",
                "evenly, curved bodies more than 1.25 times as large",
                "unevenly: cylinders become elliptical, faces become splines",
            ],
            missing: &[],
            examples: scale::EXAMPLES,
        },
        Operation {
            id: "arrange",
            folder: "arrange",
            name: "Lay parts out on a plate",
            about: arrange::ABOUT,
            built: &["outlines or boxes packed on a plane or in a box, with a gap"],
            missing: &[],
            examples: arrange::EXAMPLES,
        },
        Operation {
            id: "construction",
            folder: "construction",
            name: "Helping planes, axes and points",
            about: construction::ABOUT,
            built: &[
                "plane beside a plane or face",
                "plane turned around a line",
                "plane through three points",
                "plane by a point and a direction",
                "axis by a line",
                "plane in the middle between two faces, through two edges",
                "plane touching a round face, at an angle or at a point",
                "plane across a path at a distance",
                "axis where two planes meet, axis square to a face at a point",
                "axis of a cylinder, cone or ring",
                "point at a corner, where two edges, three planes, or an edge and a plane meet; centre of a circle, ball or ring",
            ],
            missing: &[],
            examples: construction::EXAMPLES,
        },
        Operation {
            id: "pattern_places",
            folder: "pattern_places",
            name: "Copies on given places",
            about: pattern_places::ABOUT,
            built: &[
                "on given points",
                "turned into given frames",
                "square grid inside an outline",
                "hexagonal grid inside an outline",
                "at random inside an outline",
                "pattern of a pattern",
                "size changes from copy to copy",
                "angle changes from copy to copy",
            ],
            missing: &[],
            examples: pattern_places::EXAMPLES,
        },
    ],
};
