// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The store: exact bodies in a file of their own, every number with all its bits, so that another run of a program can go
//! on where one ended: measure, write a STEP file, cut.
//!
//! The other formats lose something: GLB, STL and 3MF hold triangles, and STEP describes the faces anew. What is read here
//! has the same faces and edges, in the same order and with the same measures, as what was written. The faces and edges
//! themselves can be in the file, too: to find them again takes seconds for a large body, and the number of a face that
//! somebody has noted would mean another face as soon as a later version of `body::topology` counted otherwise.
//!
//! It is no format for others: a version of this crate reads the files of its own version, and refuses all others.
//!
//! | Bytes | What they hold |
//! | --- | --- |
//! | 8 | `89 45 58 42 0D 0A 1A 0A`: they change when a file is copied as if it were text |
//! | 4 | the version, 1 |
//! | 8 | the length of the whole file |
//! | any | the content: name, program, surfaces, borders, looks, parts, items, assembly, as the fields of [`Stored`] come |
//! | 32 | the SHA-256 of everything before |
//!
//! The lowest byte of a number comes first. A number with a point is an IEEE 754 one with 64 bits, a count or a number of
//! something has 32. A list is its count and then its entries, a text the list of its bytes in UTF-8. What can be one of
//! several kinds, or be missing, begins with a byte that tells which.

mod check;
mod dressed;
mod read;
mod ruler;
mod write;

use crate::{Assembly, Error, Item, Look, Part, Scene};
use body::{Body, Shapes, Topology};
use num::Matrix;

pub use dressed::{Dressed, Worn};
pub use read::read;
pub use ruler::{Pick, Ruler};
pub use write::write;

const BEGIN: [u8; 8] = [0x89, b'E', b'X', b'B', b'\r', b'\n', 0x1a, b'\n'];
const VERSION: u32 = 1;
/// How many bytes come before the content, and behind it.
const HEAD: usize = 20;
const CHECKSUM: usize = 32;

/// What a file holds: a [`Scene`] that belongs to nobody else.
#[derive(Clone, Debug, Default)]
pub struct Stored {
    /// The title.
    pub name: String,
    /// The program that wrote the file.
    pub program: String,
    /// The surfaces that the triangles of the bodies name, and the borders between them.
    pub shapes: Shapes,
    /// The looks that parts and faces name by their number.
    pub looks: Vec<Look>,
    /// Each body once.
    pub parts: Vec<StoredPart>,
    /// Where the bodies stand.
    pub items: Vec<StoredItem>,
    /// The components of the document, where it has some.
    pub assembly: Option<Assembly>,
}

/// A body with its name and look, as [`Part`].
#[derive(Clone, Debug, PartialEq)]
pub struct StoredPart {
    /// The name of the body.
    pub name: String,
    /// In its own coordinates, in millimetres.
    pub body: Body,
    /// Its faces and edges, where the writer knew them.
    pub topology: Option<Topology>,
    /// Its number in `looks`.
    pub look: Option<usize>,
    /// Faces with a look of their own: the number of the face in `body::Topology`, and that of the look.
    pub faces: Vec<(u32, usize)>,
}

/// A body at its place, as [`Item`].
#[derive(Clone, Debug, PartialEq)]
pub struct StoredItem {
    /// The name of the body at this place.
    pub name: String,
    /// Its number in `parts`.
    pub part: usize,
    /// Where the body goes; `None` where it stays.
    pub place: Option<Matrix>,
}

impl Stored {
    /// The same for the writers of other files.
    pub fn scene<'a>(&'a self) -> Scene<'a> {
        let part = |part: &'a StoredPart| Part {
            name: &part.name,
            body: &part.body,
            look: part.look,
            faces: part.faces.clone(),
        };
        let item = |item: &'a StoredItem| Item { name: &item.name, part: item.part, place: item.place };
        Scene {
            name: &self.name,
            program: &self.program,
            shapes: &self.shapes,
            looks: self.looks.clone(),
            parts: self.parts.iter().map(part).collect(),
            items: self.items.iter().map(item).collect(),
        }
    }

    /// The faces and edges of each part, as [`write`] takes them.
    pub fn topologies(&self) -> Vec<Option<&Topology>> {
        self.parts.iter().map(|part| part.topology.as_ref()).collect()
    }

    /// Whether everything that names something finds it, as `write` and `read` make sure. Fields can be changed.
    fn check(&self) -> Result<(), Error> {
        check::check(&self.scene(), &self.topologies(), self.assembly.as_ref())
    }

    /// The body that stands in the scene under this name, and where; of several with one name the first.
    pub fn find(&self, name: &str) -> Option<(&Body, Matrix)> {
        let item = self.items.iter().find(|item| item.name == name)?;
        Some((&self.parts.get(item.part)?.body, item.place.unwrap_or(Matrix::IDENTITY)))
    }
}
