// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Makes a smooth surface from a cage of points and faces, and an exact body from that surface.
//!
//! ```
//! use body::Shapes;
//! use form::{Faces, Limits, Meets, quad_ball, smooth_body};
//! use num::Vec3;
//!
//! let ball = quad_ball(Vec3::ZERO, 20.0, 2, Meets::Surface)?;
//! let mut shapes = Shapes::default();
//! let (body, smooth) = smooth_body(&mut shapes, &ball, Faces::Large, &Limits::default())?;
//! assert!(body.solid && smooth.gap <= 0.0005);
//! # Ok::<(), num::Error>(())
//! ```

mod bevel;
mod bezier;
mod bridge;
mod cage;
mod choose;
mod crease;
mod crossing;
mod divide;
mod extend;
mod fine;
mod fit;
mod from_body;
mod layout;
mod limit;
mod net;
mod pieces;
mod pipe;
mod pull;
mod quads;
mod sections;
mod smooth;
mod start;
mod straighten;
mod symmetry;
mod tcage;
mod thick;
mod through;
mod weld;

pub use bevel::{Inset, bevel_edges, inset, slide_edges};
pub use bridge::{End, Fill, bridge, fill_hole};
pub use cage::{Cage, SHARPEST, edge};
pub use choose::{
    Chain, EdgeRing, edge_loop, edge_ring, edges_between, face_strip, faces_with, points_of, shortest_way,
};
pub use crease::{crease, crease_angle, crease_border, sharp_points, uncrease, unsharp_points};
pub use crossing::crossing;
pub use divide::{Changed, Loops, cut_face, cut_faces, divide_all_flat, divide_faces, insert_loop, insert_point};
pub use extend::{Creased, Extruded, Grown, Way, extrude_each, extrude_edges, extrude_faces};
pub use fit::{FitOptions, Fitted, fit, fit_points, pulled_onto};
pub use from_body::{CageOf, CageOptions, Division, cage_of};
pub use pipe::{Node, PipeOptions, pipe};
pub use pull::{Falloff, along_normals, move_edges, move_faces, move_points, pull_soft, pull_surface};
pub use quads::{QuadOptions, quads_of};
pub use sections::{Station, extruded, lofted, swept, turned};
pub use smooth::{Faces, Limits, Smooth, smooth, smooth_body};
pub use start::{Ends, Meets, ball, cuboid, cylinder, quad_ball, ring, sheet};
pub use straighten::{Onto, Straight, cylindrify, even_spacing, flatten, match_rim, round_loop, smoothen, straighten};
pub use symmetry::{Symmetry, mirrored_half, symmetric, turned_copies};
pub use tcage::{Cut, TCage, TFace};
pub use thick::{Thick, Wall, surface_offset, thicken};
pub use weld::{WeldAt, Welded, delete_faces, erase_edges, erase_points, merge_edges, merge_rims, unweld_edges};
pub use weld::{weld_near, weld_points};
