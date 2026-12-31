// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Files. The examples lie in the folders of the operations.

mod dxf;
mod gltf;
mod other_files;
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
            built: &[
                "read bodies with exact faces, names, colours, parts",
                "write the same",
                "read curves on surfaces, single curves and points",
                "dimensions and tolerances (AP242)",
                "damaged files and faces that share no edges",
                "every kind of surface and curve",
                "units",
                "assemblies, mirrored places and copies",
                "faces around the tips of a surface",
                "read layers",
                "read materials",
                "read checking values",
                "read hidden things",
                "read documents",
                "write layers",
                "write materials",
                "write checking values",
                "write single curves and points",
                "write hidden things",
            ],
            missing: &[],
            examples: step::EXAMPLES,
        },
        Operation {
            id: "stl",
            folder: "stl",
            name: "STL",
            about: stl::ABOUT,
            built: &["write, binary", "write as text, with chosen fineness", "read, binary and text"],
            missing: &[],
            examples: stl::EXAMPLES,
        },
        Operation {
            id: "3mf",
            folder: "three_mf",
            name: "3MF",
            about: three_mf::ABOUT,
            built: &["write with names and colours", "read"],
            missing: &[],
            examples: three_mf::EXAMPLES,
        },
        Operation {
            id: "gltf",
            folder: "gltf",
            name: "GLB",
            about: gltf::ABOUT,
            built: &["write", "read"],
            missing: &[],
            examples: gltf::EXAMPLES,
        },
        Operation {
            id: "dxf",
            folder: "dxf",
            name: "DXF",
            about: dxf::ABOUT,
            built: &["write closed outlines with exact arcs", "write splines, layers, dimensions", "read"],
            missing: &[],
            examples: dxf::EXAMPLES,
        },
        Operation {
            id: "other_files",
            folder: "other_files",
            name: "Other formats",
            about: other_files::ABOUT,
            built: &[
                "IGES in and out",
                "OBJ, PLY, OFF in and out",
                "SVG and PDF out",
                "OpenCascade's own BREP text in and out",
                "USD out",
            ],
            missing: &["SAT out", "Fusion's own archive (F3D)"],
            examples: other_files::EXAMPLES,
        },
    ],
};
