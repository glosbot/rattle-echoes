// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Files. The examples lie in the folders of the operations.

mod dxf;
mod gltf;
mod step;
mod stl;
mod three_mf;

use crate::{Group, Operation};

pub(crate) const GROUP: Group = Group {
    folder: "files",
    name: "Files",
    operations: &[
        Operation {
            id: "step",
            folder: "step",
            name: "STEP",
            about: step::ABOUT,
            built: &["read bodies with exact faces, names, colours, parts", "write the same"],
            missing: &["read curves on surfaces, single curves and points", "dimensions and tolerances (AP242)"],
            examples: step::EXAMPLES,
        },
        Operation {
            id: "stl",
            folder: "stl",
            name: "STL",
            about: stl::ABOUT,
            built: &["write, binary"],
            missing: &["write as text, with chosen fineness", "read, binary and text"],
            examples: stl::EXAMPLES,
        },
        Operation {
            id: "3mf",
            folder: "three_mf",
            name: "3MF",
            about: three_mf::ABOUT,
            built: &["write with names and colours"],
            missing: &["read"],
            examples: three_mf::EXAMPLES,
        },
        Operation {
            id: "gltf",
            folder: "gltf",
            name: "GLB",
            about: gltf::ABOUT,
            built: &["write"],
            missing: &["read"],
            examples: gltf::EXAMPLES,
        },
        Operation {
            id: "dxf",
            folder: "dxf",
            name: "DXF",
            about: dxf::ABOUT,
            built: &["write closed outlines with exact arcs"],
            missing: &["write splines, layers, dimensions", "read"],
            examples: dxf::EXAMPLES,
        },
        Operation {
            id: "other_files",
            folder: "other_files",
            name: "Other formats",
            about: "",
            built: &[],
            missing: &[
                "IGES in and out",
                "OBJ, PLY, OFF in and out",
                "SVG and PDF out",
                "OpenCascade's own BREP text in and out",
                "SAT, USD out",
                "Fusion's own archive (F3D)",
            ],
            examples: &[],
        },
    ],
};
