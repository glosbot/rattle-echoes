// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Measuring. The examples lie in the folders of the operations.

mod box_around;
mod distance;
mod inside;
mod interference;
mod mass;
mod measure;

use crate::{Group, Operation};

pub(crate) const GROUP: Group = Group {
    folder: "measuring",
    name: "Measuring",
    operations: &[
        Operation {
            id: "mass",
            folder: "mass",
            name: "Volume, area, centre, inertia",
            about: mass::ABOUT,
            built: &[
                "volume, area, centre of flat and round bodies",
                "the same with spline faces",
                "moments and main axes of inertia",
            ],
            missing: &["a warranted error for each number"],
            examples: mass::EXAMPLES,
        },
        Operation {
            id: "box_around",
            folder: "box_around",
            name: "Box around a body",
            about: box_around::ABOUT,
            built: &["along the axes, exact", "along any given axes"],
            missing: &["the smallest box in any direction"],
            examples: box_around::EXAMPLES,
        },
        Operation {
            id: "distance",
            folder: "distance",
            name: "Smallest distance",
            about: distance::ABOUT,
            built: &["between bodies, faces, edges, points", "angle between faces and edges"],
            missing: &[],
            examples: distance::EXAMPLES,
        },
        Operation {
            id: "inside",
            folder: "inside",
            name: "Is a point inside",
            about: inside::ABOUT,
            built: &["in a body", "on a face"],
            missing: &[],
            examples: inside::EXAMPLES,
        },
        Operation {
            id: "ray",
            folder: "ray",
            name: "Shoot a ray at a body",
            about: "",
            built: &[],
            missing: &["all faces that a ray meets, in order, exactly"],
            examples: &[],
        },
        Operation {
            id: "interference",
            folder: "interference",
            name: "Do bodies overlap",
            about: interference::ABOUT,
            built: &["common room of two solids, with its volume"],
            missing: &[],
            examples: interference::EXAMPLES,
        },
        Operation {
            id: "curvature_map",
            folder: "curvature_map",
            name: "Quality of a surface",
            about: "",
            built: &[],
            missing: &["draft angle, bend and smoothness of borders over a whole body", "thinnest wall"],
            examples: &[],
        },
        Operation {
            id: "measure",
            folder: "measure",
            name: "Slopes and undercuts of faces",
            about: measure::ABOUT,
            built: &["slope of every face for a direction", "undercuts for a direction"],
            missing: &[],
            examples: measure::EXAMPLES,
        },
    ],
};
