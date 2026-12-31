// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Rounding, bevelling, hollowing. The examples lie in the folders of the operations.

mod chamfer;
mod draft;
mod fillet;
mod fillet_face;
mod round_all;
mod shell;

use crate::{Group, Operation};

pub(crate) const GROUP: Group = Group {
    folder: "edges",
    name: "Rounding, bevelling, hollowing",
    operations: &[
        Operation {
            id: "fillet",
            folder: "fillet",
            name: "Round edges",
            about: fillet::ABOUT,
            built: &[
                "straight edge between flat faces, outer",
                "straight edge, inner (adds material)",
                "straight edge beside bent faces",
                "circle: rim of a pin or hole",
                "ellipse, or edge between two round faces",
                "spline edge",
                "chain of edges that go on into each other",
                "two roundings that meet in a mitre",
                "corner of three, same radius, ball",
                "outer edge that goes on as an inner one, both rounded flat",
                "corner of three with different radii",
                "corner of three beside a round face, or with a very sharp angle",
                "corner of three as a soft patch (setback)",
                "one rounding that ends in a corner of four or more faces",
                "radius that changes along the edge: two ends, several places",
                "as wide as a given chord instead of a radius",
                "same bend as the neighbours (G2)",
                "different radii on edges that go on into each other",
                "radius larger than that of the corner around which it runs",
                "rounding wide enough to cover a whole face beside it, or a hole in it",
                "the ball runs into another part of the body, over a corner of it or into a narrow hollow",
                "end where one face beside the edge goes on into another, or in a face along the edge",
                "beside an almost flat cone, or a face that turns or bends away along the edge",
                "arc whose rounding ends in a slanted face",
                "edges that branch",
                "chain that is outer in one part and inner in another",
                "edge that is almost smooth or almost a knife",
                "without the edges that go on from it (tangent chain switched off)",
            ],
            missing: &[],
            examples: fillet::EXAMPLES,
        },
        Operation {
            id: "fillet_face",
            folder: "fillet_face",
            name: "Round between faces",
            about: fillet_face::ABOUT,
            built: &[
                "a whole face becomes round (full round)",
                "between two faces that do not touch",
                "all edges by a rule: of a face, between faces, all outer or inner ones",
            ],
            missing: &[],
            examples: fillet_face::EXAMPLES,
        },
        Operation {
            id: "chamfer",
            folder: "chamfer",
            name: "Bevel edges",
            about: chamfer::ABOUT,
            built: &[
                "same distance on both sides, straight edge",
                "circle: rim of a pin or hole",
                "two distances",
                "distance and angle",
                "chain of edges that go on into each other",
                "corner of three, flat faces",
                "two bevels that meet in a mitre",
                "along an ellipse or a spline",
                "beside a face that bends away from the edge, beside a flat cone",
                "corner of three with a round face",
                "end at a round wall, along an arc in a slanted face, or in a corner of four or more faces",
                "corner kinds: mitre, soft patch",
                "different sizes on edges that go on into each other",
            ],
            missing: &[],
            examples: chamfer::EXAMPLES,
        },
        Operation {
            id: "shell",
            folder: "shell",
            name: "Hollow out",
            about: shell::ABOUT,
            built: &[
                "flat faces, one or more openings",
                "round faces: cylinder, cone, ball, ring",
                "spline faces",
                "inwards, outwards, both",
                "a different thickness for single faces",
                "no opening (closed hollow)",
                "roundings that vanish inside",
                "faces that vanish inside, corners of four faces that fall apart",
                "round outer edges",
            ],
            missing: &[],
            examples: shell::EXAMPLES,
        },
        Operation {
            id: "draft",
            folder: "draft",
            name: "Slant faces",
            about: draft::ABOUT,
            built: &[
                "flat faces around a fixed plane, one angle",
                "cylinders and cones",
                "two angles on both sides of a parting line",
                "with the faces that go on from them",
                "roundings beside a wall that keep their radius",
                "around an edge",
                "round walls, with a plane or a pull at a slope",
            ],
            missing: &[],
            examples: draft::EXAMPLES,
        },
        Operation {
            id: "round_all",
            folder: "round_all",
            name: "Round all edges of a body at once",
            about: round_all::ABOUT,
            built: &["every outer edge and corner, as rolled over by a ball"],
            missing: &[],
            examples: round_all::EXAMPLES,
        },
    ],
};
