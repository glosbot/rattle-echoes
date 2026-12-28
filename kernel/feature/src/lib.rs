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

mod boundary;
mod chamfer;
mod checks;
mod coil;
mod draft;
mod evolved;
mod extrude;
mod faces;
mod fillet;
mod ground;
pub mod hole;
mod lettering;
mod loft;
mod mould;
mod moved;
mod outline;
mod pattern;
mod pipe;
pub mod plastic;
mod primitive;
mod project_on;
mod revolve;
mod sew;
mod sheet;
mod shell;
mod skin;
mod split;
pub mod surface;
mod sweep;
mod sweep_solid;
mod taper;
pub mod thread;
mod turned;
mod walls;

pub use boundary::{FaceKnife, Space, Spaces, Wall, spaces, split_face};
pub use chamfer::{Bevel, BevelSize, chamfer};
pub use coil::{Across, Beside, Coil, CoilSize, Hook, Spring, SpringEnd, Wire, coil, compression, tension, wire};
pub use draft::{Around, Draft, Slant, draft};
pub use evolved::{Evolved, evolved};
pub use extrude::{Extrude, Extrusion, Start, Thin, Until, extrude, extrusion};
pub use faces::{Target, delete_face, move_face, offset_face, open_face, replace_face, round_face};
pub use fillet::{Radius, Rounding, chosen, fillet, fillet_and_rules, tangent_chain, tangent_run};
pub use lettering::{Ends, Relief, Seat, letters_straight, letters_wrapped};
pub use loft::{FaceSection, Loft, LoftEnd, LoftWays, Section, face_section, loft, loft_with};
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
pub use pipe::{Pipe, PipeSection, pipe};
pub use primitive::{End, cone, cuboid, elliptical_cone, sphere, torus};
pub use project_on::{Throw, project_on, wrap_on};
pub use revolve::{
    Revolve, RevolveTo, TurnUntil, projected_axis, revolve, revolve_aslant, revolve_face, revolve_thin,
    revolve_thin_to, revolve_to,
};
pub use sew::sew;
pub use sheet::{Beyond, extend, offset, thicken};
pub use shell::{Corners, OwnWall, Shell, shell};
pub use split::{Knife, split};
pub use sweep::{Fit, PathCorners, Stand, Sweep, Ways, sweep, sweep_by};
pub use sweep_solid::{SweepSolid, sweep_solid};
