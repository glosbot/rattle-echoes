// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! BREP files, the text format of OpenCascade: bodies with exact faces, the parts that they are put together from, and loose
//! curves and points.
//!
//! It is how bodies go to OpenCascade and come back without loss: planes, cylinders, cones, spheres, rings and splines are
//! written as what they are, every number with all its digits, and edges and corners that faces share stay shared. The
//! format has no names and no colors, and no unit; its numbers are millimetres here.
//!
//! All three versions of the text are read, with every kind of curve and surface that they know: what is no curve or surface
//! of the kernel, such as a hyperbola or an offset surface, becomes a spline within 1e-7 mm. Version 1 is written, which every
//! edition of OpenCascade reads.
//!
//! ```
//! use io::brep::{self, Brep, Spot};
//! use num::Vec3;
//!
//! let mut file = Brep::default();
//! file.loose.spots.push(Spot { name: String::new(), color: None, at: Vec3::new(1.0, 2.0, 3.0) });
//! let back = brep::read(&brep::write(&file)?)?;
//! assert_eq!(back.loose.spots[0].at, Vec3::new(1.0, 2.0, 3.0));
//! # Ok::<(), io::Error>(())
//! ```

mod geometry;
mod places;
pub(crate) mod shared;
mod text;
mod tree;
mod write;

pub use shared::{Loose, Spot, Wire};
pub use write::write;

use crate::Error;
use crate::exact::Model;
use std::collections::BTreeMap;

/// What a BREP file holds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Brep {
    /// The parts and their bodies, in millimetres.
    pub model: Model,
    /// Curves and points that belong to no body, in the coordinates of the model.
    pub loose: Loose,
    /// What the file has and the rest lacks, with its count, such as faces that are only triangles. Empty for a file that
    /// was read completely.
    pub left_out: BTreeMap<String, usize>,
    /// Faults of the file that could be repaired, each with its place.
    pub repairs: Vec<Error>,
}

/// Reads a whole file.
///
/// An error names the line: what is not BREP text or is damaged, a border that is not closed, a solid with a hole in its skin.
/// Faces that are only triangles are counted in `Brep::left_out`.
pub fn read(data: &[u8]) -> Result<Brep, Error> {
    let mut words = text::Words::new(data);
    let version = version(&mut words)?;
    tree::tables(&mut words, version, data.len())?.finish()
}

/// Goes behind the first line and gives the version that it names.
fn version(words: &mut text::Words) -> Result<usize, Error> {
    let mut last: &[u8] = b"";
    // The line is among the first words
    for _ in 0..20 {
        let Some(word) = words.next() else { break };
        if last == b"CASCADE" && word == b"Topology" {
            let version = words.word()?;
            return match version {
                b"V1," => Ok(1),
                b"V2," => Ok(2),
                b"V3," => Ok(3),
                _ => Err(words.unlike("version 1, 2 or 3 of the text format", version)),
            };
        }
        last = word;
    }
    Err(Error::new("the beginning", "this is not a BREP file in its text form"))
}
