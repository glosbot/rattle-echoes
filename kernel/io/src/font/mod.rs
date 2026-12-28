// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Reads fonts: the exact outlines of the letters, their widths and the spacing of pairs, in the font's own units.
//! README.md beside this file says what it reads and how to call it.

mod bytes;
mod cff;
mod charstring;
mod cmap;
mod dict;
mod extras;
mod face;
mod glyf;
mod gvar;
mod kern;
mod library;
mod matrix;
mod program;
mod shape;
mod standard;
mod store;
mod tuples;
mod variation;
mod varied;
mod woff;

pub use extras::{Band, Extras, Vertical};
pub use face::Face;
pub use library::Library;
pub use variation::{Axis, Instance};

use num::{Error, Result};

/// Something is wrong with a font, or it isn't there. A letter is never replaced by another one.
fn error<T>(what: impl Into<String>) -> Result<T> {
    Err(Error::refused(what))
}
