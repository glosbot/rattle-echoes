// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A folder with one picture for each variant, and a list with their sizes.

use crate::{Painted, drawing};
use body::{Body, Shapes, measure, topology};
use num::{Error, Result, Vec3};
use std::fmt::Write;
use std::path::PathBuf;

/// The size of a picture, in dots.
const SIZE: (usize, usize) = (640, 480);
/// A light blue, an orange, a green and a violet that differ in brightness as well.
const COLOURS: [[u8; 3]; 4] = [[0x8f, 0xb4, 0xd9], [0xe0, 0x8a, 0x3c], [0x5f, 0x9e, 0x6e], [0x8a, 0x6f, 0xb0]];

/// Collects pictures in a folder.
#[derive(Debug)]
pub struct Show {
    folder: PathBuf,
    from: Vec3,
    list: String,
}

impl Show {
    /// Writes into the folder that the program's first argument names.
    pub fn new() -> Result<Show> {
        let folder =
            std::env::args().nth(1).ok_or_else(|| Error::argument("the folder for the pictures is missing"))?;
        let folder = PathBuf::from(folder);
        std::fs::create_dir_all(&folder).map_err(|error| Error::refused(format!("the folder: {error}")))?;
        Ok(Show { folder, from: Vec3::new(1.0, -1.6, 1.1), list: String::new() })
    }

    /// The next pictures are seen from here: the direction from the bodies to the eye, not straight along z.
    pub fn from(&mut self, direction: Vec3) -> &mut Show {
        self.from = direction;
        self
    }

    /// Draws the bodies that this variant makes, each in another colour. `operation` and `variant` are the words of the
    /// list of operations. A sketch is shown as a thin plate or as thin rods.
    pub fn add(&mut self, operation: &str, variant: &str, shapes: &Shapes, bodies: &[&Body]) -> Result<()> {
        self.add_groups(operation, variant, shapes, &bodies.iter().map(|&body| vec![body]).collect::<Vec<_>>())
    }

    /// The same for bodies in groups, one colour for each group. The bodies of a group may run through each other.
    pub fn add_groups(&mut self, operation: &str, variant: &str, shapes: &Shapes, groups: &[Vec<&Body>]) -> Result<()> {
        let name = format!("{}--{}", slug(operation), slug(variant));
        let painted = groups.iter().zip(COLOURS.iter().cycle());
        let painted: Vec<Painted> = painted
            .flat_map(|(group, &colour)| group.iter().map(move |&body| Painted { body, colour, opacity: 1.0 }))
            .collect();
        let picture = drawing(shapes, &painted, self.from, SIZE)?;
        std::fs::write(self.folder.join(format!("{name}.png")), picture)
            .map_err(|error| Error::refused(format!("{name}: {error}")))?;
        let mut sizes = Vec::new();
        for group in groups {
            let [body] = group[..] else {
                sizes.push(format!("{} bodies", group.len()));
                continue;
            };
            let faces = topology(shapes, body)?.faces.len();
            let size = measure(shapes, body)?;
            let volume = if body.solid { format!("{:.6} mm3, ", size.volume) } else { String::new() };
            sizes.push(format!("{volume}{:.6} mm2, {faces} faces", size.area));
        }
        writeln!(self.list, "{name}.png | {operation} | {variant} | {}", sizes.join("; "))
            .map_err(|_| Error::broken("a line of text"))?;
        std::fs::write(self.folder.join("list.txt"), &self.list).map_err(|error| Error::refused(format!("{error}")))
    }
}

/// Small letters, digits and single strokes.
fn slug(text: &str) -> String {
    let mut slug = String::new();
    for letter in text.chars() {
        if letter.is_ascii_alphanumeric() {
            slug.push(letter.to_ascii_lowercase());
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    slug.trim_end_matches('-').to_string()
}
