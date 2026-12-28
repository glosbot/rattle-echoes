// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Files in and out: STEP, STL, 3MF, GLB, DXF, zip, JSON, PNG and TrueType fonts, a store for exact bodies, and SHA-256 to
//! name files by.
//!
//! Every module reads from bytes and writes to bytes; none of them opens a file or asks for the time. The same input gives
//! the same bytes. What comes from outside may be damaged: a reader then returns an `Error` with the place in the file.
//! Lengths are in millimetres, angles in radians, whatever the file has.

mod assembly;
mod deflate;
pub mod dxf;
mod error;
pub mod font;
pub mod glb;
mod hash;
pub mod json;
pub mod png;
mod scene;
pub mod step;
pub mod stl;
pub mod store;
pub mod threemf;
pub mod zip;

pub use assembly::{Assembly, Use};
pub use body::exact;
pub use error::Error;
pub use hash::{Sha256, sha256};
pub use scene::{Item, Look, Part, Scene};
