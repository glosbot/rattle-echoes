// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Measuring. The examples lie in the folders of the operations.

mod box_around;
mod curvature_map;
mod distance;
mod inside;
mod interference;
mod mass;
mod measure;
mod ray;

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
                "a warranted error for each number",
            ],
            missing: &[],
            examples: mass::EXAMPLES,
        },
        Operation {
            id: "box_around",
            folder: "box_around",
            name: "Box around a body",
            about: box_around::ABOUT,
            built: &["along the axes, exact", "along any given axes", "the smallest box in any direction"],
            missing: &[],
            examples: box_around::EXAMPLES,
        },
        Operation {
            id: "distance",
            folder: "distance",
            name: "Smallest distance",
            about: distance::ABOUT,
            built: &[
                "between bodies, faces, edges, points",
                "angle between faces and edges",
                "the largest distance between two things",
            ],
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
            about: ray::ABOUT,
            built: &["all faces that a ray meets, in order, exactly"],
            missing: &[],
            examples: ray::EXAMPLES,
        },
        Operation {
            id: "interference",
            folder: "interference",
            name: "Do bodies overlap",
            about: interference::ABOUT,
            built: &["common room of two solids, with its volume", "clashes of a whole assembly"],
            missing: &[],
            examples: interference::EXAMPLES,
        },
        Operation {
            id: "curvature_map",
            folder: "curvature_map",
            name: "Quality of a surface",
            about: curvature_map::ABOUT,
            built: &["draft angle, bend and smoothness of borders over a whole body", "thinnest wall"],
            missing: &[],
            examples: curvature_map::EXAMPLES,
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
