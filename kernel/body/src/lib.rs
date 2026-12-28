// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Closed solids and open surface bodies: cut, join, intersect, split and measure them, and take flat sections. Lengths
//! are in millimetres.

pub mod exact;
pub mod faces;
mod light;
pub mod measure;
mod mesh;
pub mod partition;
mod section;
mod shape;
pub mod solid;
mod topology;

pub use light::{Coarse, Light, Seen, light};
pub use mesh::Mesh;
pub use section::{
    Crossings, Look, Piece, Sections, Trimmed, Wire, by_parameter, crossings, crossings_with, outline, section,
    section_of_bodies, shadow, silhouette, together,
};
pub use shape::{Body, Border, Shapes};
pub use solid::bodies::{
    common, common_near, contact, cut, cut_each, cut_near, intersect, join, join_near, pieces, rough, split,
};
pub use solid::origin::{Origins, Source, origins};
pub use topology::{
    Edge, Face, Loop, Measure, Topology, astray, examine, lines, measure, topology, topology_and_astray,
};
