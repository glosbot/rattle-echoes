// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Closed solids and open surface bodies: cut, join, intersect, split and measure them, and take flat sections. Lengths
//! are in millimetres.

pub mod convert;
pub mod exact;
pub mod faces;
pub mod groups;
pub mod heal;
mod itself;
mod known;
mod light;
pub mod many;
pub mod measure;
mod mesh;
pub mod partition;
mod section;
mod shape;
pub mod solid;
mod topology;
pub mod triangles;

pub use itself::{SelfCrossing, crosses_itself, uncrossed};
pub use light::{Coarse, Light, Seen, light};
pub use mesh::Mesh;
pub use section::{
    Crossings, Look, Piece, Sections, Trimmed, Wire, by_parameter, by_parts, crossings, crossings_with, outline,
    section, section_of_bodies, shadow, silhouette, together,
};
pub use shape::{Body, Border, Shapes};
pub use solid::bodies::{
    Work, by_tools, by_tools_near, common, common_near, counts_on, cut, cut_each, cut_near, intersect, join, join_near,
    pieces, rough, split,
};
pub use solid::origin::{Origins, Source, origins, traced};
pub use solid::specks::without_specks;
pub use solid::touch::contact;
pub use topology::{
    Edge, Face, Loop, Measure, Topology, astray, examine, lines, measure, topology, topology_and_astray,
};
