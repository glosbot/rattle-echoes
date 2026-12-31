// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Files in and out: STEP, IGES and BREP for exact bodies; STL, 3MF, GLB, OBJ, PLY, OFF and AMF for triangles, USD out; DXF
//! and SVG for outlines; zip, JSON, PNG and TrueType fonts, a store for exact bodies, and SHA-256 to name files by.
//!
//! Every module reads from bytes and writes to bytes; none of them opens a file or asks for the time. The same input gives
//! the same bytes. What comes from outside may be damaged: a reader then returns an `Error` with the place in the file.
//! Lengths are in millimetres, angles in radians, whatever the file has.

pub mod amf;
mod assembly;
pub mod brep;
mod deflate;
pub mod dxf;
mod error;
pub mod f3d;
pub mod font;
pub mod glb;
mod hash;
pub mod iges;
pub mod json;
pub mod model;
pub mod obj;
pub mod off;
pub mod ply;
pub mod png;
pub mod sat;
mod scene;
pub mod step;
pub mod stl;
pub mod store;
pub mod svg;
mod text;
pub mod threemf;
pub mod usd;
mod xml;
pub mod zip;

pub use assembly::{Assembly, Use};
pub use body::exact;
pub use error::Error;
pub use hash::{Sha256, sha256};
pub use model::{Fineness, Model, Picture, Placed, Triangles, Unit};
pub use scene::{Item, Look, Part, Scene};
