// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Pulling and repairing faces. The examples lie in the folders of the operations.

mod check;
mod delete_face;
mod history;
mod merge_faces;
mod move_face;
mod offset_face;
mod open_face;
mod replace_face;

use crate::{Group, Operation};

pub(crate) const GROUP: Group = Group {
    folder: "faces",
    name: "Pulling and repairing faces",
    operations: &[
        Operation {
            id: "history",
            folder: "history",
            name: "Which face became which",
            about: history::ABOUT,
            built: &["faces known again by their surface"],
            missing: &["for every step a list: new, changed and lost faces and edges, by number"],
            examples: history::EXAMPLES,
        },
        Operation {
            id: "offset_face",
            folder: "offset_face",
            name: "Push and pull faces",
            about: offset_face::ABOUT,
            built: &[
                "flat faces, neighbours follow",
                "round faces: a hole becomes wider, a rounding gets another radius",
                "free faces",
            ],
            missing: &[],
            examples: offset_face::EXAMPLES,
        },
        Operation {
            id: "move_face",
            folder: "move_face",
            name: "Move and turn faces",
            about: move_face::ABOUT,
            built: &["faces shifted or turned, neighbours follow"],
            missing: &[],
            examples: move_face::EXAMPLES,
        },
        Operation {
            id: "replace_face",
            folder: "replace_face",
            name: "Replace a face",
            about: replace_face::ABOUT,
            built: &["by a plane, a face or a surface body, neighbours follow"],
            missing: &[],
            examples: replace_face::EXAMPLES,
        },
        Operation {
            id: "delete_face",
            folder: "delete_face",
            name: "Take faces away and close the gap",
            about: delete_face::ABOUT,
            built: &["holes, pockets, bosses", "roundings and bevels", "without closing: gives a surface body"],
            missing: &[],
            examples: delete_face::EXAMPLES,
        },
        Operation {
            id: "merge_faces",
            folder: "merge_faces",
            name: "One face out of several on the same surface",
            about: merge_faces::ABOUT,
            built: &["after joining and cutting, by itself"],
            missing: &["neighbours on different surfaces become one free surface within a tolerance"],
            examples: merge_faces::EXAMPLES,
        },
        Operation {
            id: "feature_find",
            folder: "feature_find",
            name: "Recognise holes, roundings and pockets of a foreign body",
            about: "",
            built: &[],
            missing: &["lists of holes, roundings, bevels, pockets with their sizes"],
            examples: &[],
        },
        Operation {
            id: "heal",
            folder: "heal",
            name: "Repair a damaged body from a file",
            about: "",
            built: &[],
            missing: &[
                "order and direction of edges, missing seams, gaps in outlines",
                "faces that look the wrong way",
                "edges and faces that are too small",
                "outlines that cross themselves",
            ],
            examples: &[],
        },
        Operation {
            id: "check",
            folder: "check",
            name: "Is a body valid",
            about: check::ABOUT,
            built: &["closed, every edge with two faces", "edges that lie beside their faces"],
            missing: &["a body that crosses itself", "small faces, short edges, open borders as a list"],
            examples: check::EXAMPLES,
        },
        Operation {
            id: "convert_shape",
            folder: "convert_shape",
            name: "Other form of the same body",
            about: "",
            built: &[],
            missing: &[
                "all faces as NURBS or Bezier patches",
                "faces divided by angle, area, at a seam or at a kink",
                "NURBS faces recognised as planes, cylinders, cones, balls, rings",
            ],
            examples: &[],
        },
        Operation {
            id: "open_face",
            folder: "open_face",
            name: "Take faces away and leave the gap",
            about: open_face::ABOUT,
            built: &["faces taken away without closing the gap, leaves a surface body"],
            missing: &[],
            examples: open_face::EXAMPLES,
        },
    ],
};
