// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What stands beside the bodies: layers, hidden things, materials, properties, other files, and single curves and
//! points. `read` fills `Extra`, `write` puts it into a file.

mod documents;
mod measure;
mod properties;
mod show;
mod spots;
mod write;

pub use write::write;

use super::Reader;
use crate::Error;

/// Reads them into `Reader::extra`. The single curves and points are read with the bodies, before.
pub fn read(reader: &mut Reader) -> Result<(), Error> {
    let mut index = spots::Index::new(reader)?;
    show::layers(reader, &mut index)?;
    show::hidden(reader, &mut index)?;
    properties::read(reader, &mut index)?;
    documents::read(reader, &mut index)
}
