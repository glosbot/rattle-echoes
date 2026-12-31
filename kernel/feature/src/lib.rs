// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Extrude, revolve, loft, sweep, fillet, chamfer, shell and the other steps that make bodies.
//!
//! A step makes new bodies or changes one body. It never looks at the other bodies of the design: which of them a tool
//! is joined to or cut from is the caller's decision, and `body` computes it. Lengths are in millimetres, angles in
//! radians.
//!
//! Nobody has to tell which faces a step has made: they lie on the surfaces that its body has and the body before did
//! not have, and the end face of an extrusion lies on the plane at its end.

mod arrange;
mod boundary;
mod chamfer;
mod checks;
mod coil;
pub mod deform;
mod draft;
mod evolved;
mod extrude;
mod faces;
mod fillet;
mod ground;
mod heights;
pub mod helpers;
pub mod hole;
mod hull;
mod iso;
mod lettering;
mod loft;
mod merge;
mod minkowski;
mod mould;
mod moved;
mod outline;
mod pattern;
mod periodic;
mod pipe;
pub mod plastic;
mod primitive;
mod project_on;
mod resized;
mod revolve;
mod round;
mod sew;
mod sheet;
mod shell;
mod skin;
mod split;
mod spun;
pub mod surface;
mod sweep;
mod sweep_solid;
mod taper;
pub mod thread;
mod turned;
mod twisted;
mod walls;

pub use arrange::{
    Arrangement, Board, Box3, Container, Filled, Layout, MOST_COPIES, MOST_PLATES, MOST_TURNS, Nesting, Packing, Part,
    Placed, PlacedBox, Plate, PlateUse, Pose, Poses, Rect, arrange, arrange_boxes, arrange_rectangles, check_layout,
    clearance, turns_every,
};
pub use boundary::{FaceKnife, Space, Spaces, Wall, spaces, split_face};
pub use chamfer::{Bevel, BevelCorner, BevelSize, chamfer, chamfer_with};
pub use coil::{Across, Beside, Coil, CoilSize, Hook, Spring, SpringEnd, Wire, coil, compression, tension, wire};
pub use draft::{Around, Draft, Slant, draft};
pub use evolved::{Evolved, evolved};
pub use extrude::{Extrude, Extrusion, Start, Thin, Until, extrude, extrusion};
pub use faces::{Target, delete_face, move_face, offset_face, open_face, replace_face, round_face};
pub use fillet::{
    Radius, Rounding, Setback, chosen, fillet, fillet_and_rules, fillet_soft, tangent_chain, tangent_run,
};
pub use heights::{Floor, Heights, MAX_CELLS, Pixels, heights_facets, heights_smooth, picture_heights};
pub use hull::{Hulled, hull};
pub use iso::{face_lines, face_lines_at, face_place};
pub use lettering::{Ends, Relief, Seat, letters_straight, letters_wrapped};
pub use loft::{FaceSection, Loft, LoftEnd, LoftWays, Section, face_section, loft, loft_with};
pub use merge::merge_faces;
pub use minkowski::minkowski;
pub use mould::{
    Halves, Parting, PartingLine, Slope, Undercut, allow_shrinkage, parting, parting_surface, slopes, split_mould,
    split_silhouette, undercuts,
};
pub use moved::{Axis, mirror, moved, scale, turn};
pub use pattern::{
    Along, Change, Distance, Feature, Operation, Row, Step, along, circle, circle_level, combined, copies, feature_of,
    grid, hexagonal, joined, mirrored, onto_frames, onto_points, random, repeated, repeated_faces, rows, screw, square,
    varied, without,
};
pub use periodic::{Overhang, Periodic, Twin, periodic, periodic_together, repeated_cell};
pub use pipe::{Pipe, PipeSection, pipe};
pub use primitive::{
    End, Wedge, cone, cone_slice, cuboid, elliptical_cone, half_space, pyramid, sphere, sphere_part, torus, torus_part,
    torus_slice, twisted_wedge, wedge,
};
pub use project_on::{Throw, project_on, wrap_on};
pub use resized::resized;
pub use revolve::{
    Revolve, RevolveTo, TurnUntil, projected_axis, revolve, revolve_aslant, revolve_face, revolve_thin,
    revolve_thin_to, revolve_to,
};
pub use round::{Rule, edges_by_rule, full_round, round_all, round_between};
pub use sew::sew;
pub use sheet::{Beyond, extend, extend_to, offset, thicken};
pub use shell::{Corners, OwnWall, Shell, shell};
pub use split::{Knife, split};
pub use spun::spun_profile;
pub use sweep::{Fit, PathCorners, Stand, Sweep, Ways, sweep, sweep_by};
pub use sweep_solid::{SweepSolid, sweep_solid};
pub use twisted::{Twisted, twisted};
