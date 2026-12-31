// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! STL, OBJ, PLY, OFF, AMF, 3MF, glTF and SVG files: small ones written down by hand from the descriptions of the
//! formats, bodies that go out and come back, and files with random damage.

mod amf;
#[path = "../damage/mod.rs"]
mod damage;
mod damaged;
mod gltf;
mod help;
mod obj;
mod off;
mod ply;
mod stl;
mod svg;
mod threemf;
