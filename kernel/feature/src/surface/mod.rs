// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Surface bodies: divide and trim them, give them back what was trimmed away, sew them together and take them apart,
//! turn them around, and make them from edges.
//!
//! All of it works on exact faces and not on triangles. `parts` takes the faces out of a body, `chart` lays one of them
//! out flat, `divide` cuts it there along curves, and `stitch` puts faces together to bodies.

mod chart;
mod divide;
mod loose;
mod parts;
mod patch;
mod ruled;
mod stitch;
mod trim;
mod untrim;

pub use loose::{delete_faces, reverse, unstitch};
pub use patch::{Meets, patch, patch_border};
pub use ruled::{Bend, Lean, Ruled, ruled, ruled_between};
pub use stitch::{Stitched, stitch, stitch_pieces};
pub(crate) use trim::pieces;
pub use trim::{Cutter, Keep, Lies, Piece, divided, trim};
pub use untrim::{Untrim, untrim};
