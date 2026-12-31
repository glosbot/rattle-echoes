// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Designs as a list of steps: parameters, formulas with units, names for faces that last, variants, undo, steps of one's own
//! and parts of other designs.
//!
//! ```
//! use history::{Design, Document, EdgeRef, Library, NewStep, Workshop};
//!
//! let mut design = Design::new("Angle");
//! design.parameter("long", "60 mm", "Length of the plate")?;
//! design.add(
//!     NewStep::new("block", "Plate").with("name", "Plate").with("width", "long").with("depth", 40.0).with("height", 5.0),
//! )?;
//! let edge = EdgeRef::named("Plate", &design.face("Plate", "right")?, &design.face("Plate", "back")?);
//! design.add(NewStep::new("fillet", "Corner").with("body", "Plate").with("edges", vec![edge]).with("radius", "long / 10"))?;
//!
//! let mut document = Document::new(design, Workshop::new(Library::standard()));
//! document.built().check()?;
//! document.edit("Longer", |design| design.set_parameter("long", "3 in"))?;
//! let plate = document.built().body("Plate")?;
//! let volume = 5.0 * (76.2 * 40.0 - (1.0 - std::f64::consts::PI / 4.0) * 7.62 * 7.62);
//! assert!((body::measure(&plate.shapes, &plate.body)?.volume - volume).abs() < 1e-6);
//! # Ok::<(), num::Error>(())
//! ```
//!
//! A [`Design`] is what was written, a [`Workshop`] builds it, and a [`Document`] is one that somebody works on. Lengths are in
//! millimetres, angles in radians; formulas have their units with them.

mod build;
mod changes;
mod choose;
pub mod custom;
mod design;
mod document;
mod entry;
mod files;
mod formula;
pub mod linked;
mod names;
mod operation;
mod quantity;
mod scope;
mod shown;
mod steps;
mod store;
mod variants;
mod work;

pub use build::{Built, Outcome, State, Workshop};
pub use changes::{At, Changes, Fates, changes};
pub use choose::{Among, EdgeRef, FaceRef};
pub use design::{Design, Group, NewStep, Parameter, Step};
pub use document::Document;
pub use entry::{Entry, Row, Value};
pub use files::{Files, Folder, InMemory};
pub use formula::{Name, evaluate, is_word, names, renamed};
pub use names::{Mark, MarkName};
pub use operation::{Column, Kind, Library, Make, Operation, Setting, Use};
pub use quantity::Quantity;
pub use shown::{Drawn, Named, Origins, Shown};
pub use store::{Kept, checksum, read, write};
pub use variants::{Table, Varied};
pub use work::{Made, Work};
