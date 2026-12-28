// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The fonts that the texts of sketches are drawn with.

use io::font::{Face, Library};
use num::{Error, Result};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

/// Nothing is read before the first text needs it, because a computer can have hundreds of fonts.
#[derive(Default)]
pub(crate) struct Fonts {
    folders: Vec<PathBuf>,
    library: Option<Library>,
    /// By the family in small letters, bold, italic.
    faces: HashMap<(String, bool, bool), Rc<Face>>,
}

impl Fonts {
    pub(crate) fn of(folders: Vec<PathBuf>) -> Fonts {
        Fonts { folders, ..Fonts::default() }
    }

    /// Where Fusion silently takes Arial for a font that is not installed, this is an error.
    pub(crate) fn face(&mut self, family: &str, bold: bool, italic: bool) -> Result<Rc<Face>> {
        let key = (family.to_lowercase(), bold, italic);
        if let Some(face) = self.faces.get(&key) {
            return Ok(face.clone());
        }
        if self.folders.is_empty() {
            return Err(Error::broken("this design was opened without a folder of fonts"));
        }
        let library = match &self.library {
            Some(library) => library,
            None => self.library.insert(Library::read(&self.folders)?),
        };
        let face = Rc::new(library.face(family, bold, italic)?);
        self.faces.insert(key, face.clone());
        Ok(face)
    }
}
