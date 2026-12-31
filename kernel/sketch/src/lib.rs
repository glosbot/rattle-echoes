// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves in a plane, the areas between them, constraints and dimensions, letters. Lengths are in millimetres.

mod area;
pub mod ask;
pub mod auto;
mod drawing;
pub mod edit;
mod erase;
pub mod letters;
mod offset;
mod order;
mod path;
mod plane;
mod planes;
mod project;
mod round;
pub mod shapes;
mod shift;
pub mod solver;
mod to_face;

pub use area::{Area, Border, area_of_face, areas, areas_together};
pub use drawing::{Curve, CurveKind, Drawing};
pub use offset::{AxisEdge, AxisNode, MedialAxis, Side, medial_axis};
pub use offset::{Corners, Ends, offset, offset_areas, offset_both, offset_with, outline_around};
pub use offset::{Roof, RoofEdge, RoofFace, RoofNode, roof};
pub use order::in_known_order;
pub use path::{chain, paths};
pub use plane::upright;
pub use project::{Drawn, Lines, Model, Part, Piece, Shadow, Taken, straight};
pub use project::{cut_body, cut_curves, cut_edges, cut_faces, cut_plane};
pub use project::{include, include_body, include_edges, include_faces};
pub use project::{project, project_along, project_curves, project_edges, project_faces, project_point};
pub use project::{project_body, project_corners, project_outline, project_outline_of_faces};
pub use round::round_corner;
pub use to_face::{FaceTrace, face_trace};
