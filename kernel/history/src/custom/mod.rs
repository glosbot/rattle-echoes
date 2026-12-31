// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Steps of one's own: a name, settings with their kinds, units, limits and defaults, and a function.
//!
//! ```
//! use history::{Design, Library, Mark, NewStep, Operation, Setting, Kind, Workshop};
//! use num::Vec3;
//!
//! let washer = Operation::new("washer", "A flat ring.", |work| {
//!     let (hole, thick) = (work.number("hole")? / 2.0, work.number("thick")?);
//!     let end = |z, radius| feature::End { centre: Vec3::new(0.0, 0.0, z), radius };
//!     let disc = feature::cone(&mut work.shapes, end(0.0, 2.2 * hole), end(thick, 2.2 * hole))?;
//!     let bar = feature::cone(&mut work.shapes, end(-1.0, hole), end(thick + 1.0, hole))?;
//!     let ring = body::cut(&work.shapes, &disc, &[&bar])?;
//!     let top = Vec3::new(1.5 * hole, 0.0, thick);
//!     let ring = work.fresh(ring, &[Mark::role("top", vec![top])])?;
//!     let name = work.text("name")?.to_string();
//!     work.put(&name, ring)
//! })
//! .with(Setting::new("name", "Name of the body", Kind::New))
//! .with(Setting::length("hole", "Diameter of the hole", 6.4).between(1.0, 100.0))
//! .with(Setting::length("thick", "Thickness", 1.6).from(0.1));
//!
//! let mut library = Library::standard();
//! library.add(kept(washer))?;
//! let mut design = Design::new("Washer");
//! design.add(NewStep::new("washer", "Ring").with("name", "Ring").with("hole", "8.4 mm"))?;
//! let built = Workshop::new(library).build(&design);
//! built.check()?;
//! assert_eq!(built.body("Ring")?.topology.faces.len(), 4);
//! # use history::custom::kept;
//! # Ok::<(), num::Error>(())
//! ```
//!
//! The function sees its settings, worked out, and the bodies and sketches that it asked for; it gives back bodies, sketches
//! and values. It tells the names of the faces that it makes with a [`Mark`](crate::Mark): a role and places on the face. Such
//! a step is built again, moved, switched, stored and read like any other.
//!
//! A file with such a step can come to a program that does not have the function. Then the step says so by name; its settings
//! stay as they are, and when the operation is [`kept`], so does its last body, marked as old.

use crate::Operation;

/// The operation, whose last results are written into the files of its designs.
pub fn kept(operation: Operation) -> Operation {
    Operation { keeps: true, ..operation }
}
