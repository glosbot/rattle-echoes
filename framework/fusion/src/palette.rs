// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The looks and materials that a build can reach: those of the library, by their names in Fusion's libraries, and the
//! copies that the design has made.

use material::{Entry, Head, Library, Look, Material, NONE, SceneLook, SceneMaterial, Shelf, Why};
use num::{Error, Result};
use std::rc::Rc;

/// The longest beginning of a name that the library takes with a number behind it.
const LONGEST: usize = 72;

/// The id of the look that stands first. This is our choice: nobody has written down which one it is in Fusion's
/// libraries. It counts for designs that take whatever look comes first.
const FIRST: &str = "plastic-matte-white";

/// A look or a material: its id, and the name that Fusion or the design has for it.
#[derive(Clone, Debug, PartialEq)]
pub struct Named {
    /// The word by which our library knows it.
    pub id: Rc<str>,
    /// What it is called.
    pub name: Rc<str>,
}

/// Looks, or materials.
#[derive(Clone, Debug)]
pub(crate) struct Names {
    /// What Fusion's libraries hold, as far as our library knows it: `named` real names, and words behind them.
    listed: Vec<Named>,
    named: usize,
    /// What the design has copied, in its order.
    copies: Vec<Named>,
}

#[derive(Clone, Debug)]
pub(crate) struct Palette {
    /// The materials that the design has made are own entries of it.
    library: Library,
    looks: Names,
    materials: Names,
    /// The id of the entry that each material of the design was copied from, in the order of the copies.
    origins: Vec<Rc<str>>,
    /// The looks that the design has made, in its order.
    made: Vec<Made>,
    /// Whether the design has asked for the first look by its place and not by its name.
    first_by_place: bool,
}

/// A look that the design has made. Both have the same id.
#[derive(Clone, Debug)]
struct Made {
    /// What the design reads of it. It starts from the look that was copied, as in Fusion.
    read: SceneLook,
    /// What is shown. It starts from the entry that our library has for the name, when there is one.
    shown: SceneLook,
}

/// Looks and materials are found in the same way.
pub(crate) trait Kept: Entry {
    /// Fusion's word for it in the text of an error.
    const WORD: &'static str;
    fn names(palette: &Palette) -> &Names;
    fn entry<'p>(palette: &'p Palette, id: &str) -> Result<&'p Self>;
}

impl Kept for Look {
    const WORD: &'static str = "an appearance";

    fn names(palette: &Palette) -> &Names {
        &palette.looks
    }

    fn entry<'p>(palette: &'p Palette, id: &str) -> Result<&'p Look> {
        match palette.place(id) {
            Some(place) => Ok(palette.made[place].read.look()),
            None => palette.library.looks.find(id).map_err(refused),
        }
    }
}

impl Kept for Material {
    const WORD: &'static str = "a material";

    fn names(palette: &Palette) -> &Names {
        &palette.materials
    }

    fn entry<'p>(palette: &'p Palette, id: &str) -> Result<&'p Material> {
        palette.library.materials.find(id).map_err(refused)
    }
}

impl Palette {
    pub fn new(library: Library) -> Palette {
        let looks = library.looks.all().map(|look| (&look.head, &look.search_words[..]));
        let looks = Names::list(&looks.collect::<Vec<_>>(), Some(FIRST));
        let materials = library.materials.all().map(|material| (&material.head, &[][..]));
        let materials = Names::list(&materials.collect::<Vec<_>>(), None);
        Palette { library, looks, materials, origins: Vec::new(), made: Vec::new(), first_by_place: false }
    }

    pub fn library(&self) -> &Library {
        &self.library
    }

    /// What Fusion's libraries hold, as far as our library knows it.
    pub fn listed<E: Kept>(&self) -> &[Named] {
        &E::names(self).listed
    }

    pub fn copies<E: Kept>(&self) -> &[Named] {
        &E::names(self).copies
    }

    pub fn is_copy<E: Kept>(&self, id: &str) -> bool {
        self.copies::<E>().iter().any(|copy| *copy.id == *id)
    }

    /// The name under which Fusion knows the entry with this id.
    pub fn named<E: Kept>(&self, id: &str) -> Result<Named> {
        let known = self.copies::<E>().iter().chain(self.listed::<E>()).find(|named| *named.id == *id);
        match known {
            Some(named) => Ok(named.clone()),
            None => Ok(Named { id: id.into(), name: self.entry::<E>(id)?.head().name.as_str().into() }),
        }
    }

    /// The entry with this id, as the design reads it.
    pub fn entry<E: Kept>(&self, id: &str) -> Result<&E> {
        E::entry(self, id)
    }

    /// The looks that the design has made, as they are shown.
    pub fn scene_looks(&self) -> Vec<SceneLook> {
        self.made.iter().map(|made| made.shown.clone()).collect()
    }

    /// The materials that the design has made, each behind the id that it has here.
    pub fn scene_materials(&self) -> Result<Vec<(Rc<str>, SceneMaterial)>> {
        let made = self.materials.copies.iter().zip(&self.origins).map(|(copy, origin)| {
            let material = self.entry::<Material>(&copy.id)?.clone();
            Ok((copy.id.clone(), SceneMaterial::new(material, &copy.name, origin)))
        });
        made.collect()
    }

    /// The place of a look among those that the design has made.
    fn place(&self, id: &str) -> Option<usize> {
        self.looks.copies.iter().position(|copy| *copy.id == *id)
    }

    /// Notes how the design has come to a look of Fusion's libraries: by its place there, or by its name.
    pub fn found(&mut self, look: &Named, by_place: bool) {
        if self.looks.listed.first() == Some(look) {
            self.first_by_place = by_place;
        }
    }

    /// What nobody has compared with Fusion when the design uses this look.
    pub fn assumed(&self, look: &Named) -> Option<String> {
        match self.looks.listed.iter().position(|listed| listed == look)? {
            0 if self.first_by_place => Some(format!("that '{}' is the first look of Fusion's libraries", look.name)),
            place if place >= self.looks.named => {
                Some(format!("which look of Fusion's libraries has '{}' in its name", look.name))
            }
            _ => None,
        }
    }

    pub fn copy_look(&mut self, from: &Named, name: &str) -> Result<Named> {
        self.check_free::<Look>(name)?;
        let from = match self.place(&from.id) {
            Some(place) => self.made[place].clone(),
            None => {
                let entry = SceneLook::of(&self.library, &from.id).map_err(refused)?;
                Made { read: entry.clone(), shown: entry }
            }
        };
        let others = self.scene_looks();
        let read = from.read.plain_copy(name, &others).map_err(refused)?;
        let shown = from.shown.copy(&self.library, name, &others).map_err(refused)?;
        let copy = Named { id: shown.look().head.id.as_str().into(), name: name.into() };
        self.made.push(Made { read, shown });
        self.looks.copies.push(copy.clone());
        Ok(copy)
    }

    /// The library wants names of at most 80 characters that nothing else has. The design is less strict, so there the
    /// copy may be called a little differently, but the design always finds it by the name that it gave.
    pub fn copy_material(&mut self, from: &Named, name: &str) -> Result<Named> {
        self.check_free::<Material>(name)?;
        let start: String = name.trim().chars().take(LONGEST).collect();
        let start = start.trim_end();
        let shelf: &mut Shelf<Material> = &mut self.library.materials;
        let mut made = shelf.duplicate(&from.id, start);
        let mut number = 2;
        while made.as_ref().is_err_and(|error| error.why == Why::Taken) && number < 10_000 {
            made = shelf.duplicate(&from.id, &format!("{start} {number}"));
            number += 1;
        }
        let copy = Named { id: made.map_err(refused)?.into(), name: name.into() };
        let copied = self.materials.copies.iter().position(|copy| copy.id == from.id);
        self.origins.push(copied.map_or_else(|| from.id.clone(), |place| self.origins[place].clone()));
        self.materials.copies.push(copy.clone());
        Ok(copy)
    }

    fn check_free<E: Kept>(&self, name: &str) -> Result<()> {
        if self.copies::<E>().iter().any(|copy| *copy.name == *name) {
            return Err(Error::refused(format!("{} named '{name}' already exists", E::WORD)));
        }
        Ok(())
    }

    /// Changes a copy, both what the design reads and what is shown. The number is how much light goes through the entry
    /// of the library that the look comes from. What Fusion's libraries hold cannot be changed.
    pub fn change_look(&mut self, named: &Named, change: impl Fn(&mut Look, f64)) -> Result<()> {
        let place = self.place(&named.id).ok_or_else(|| of_library(named))?;
        let changed = |look: &SceneLook| {
            let origin = self.library.looks.find(look.based_on().unwrap_or(NONE))?;
            let mut look = look.clone();
            change(look.change()?, origin.transmission);
            look.check()?;
            Ok(look)
        };
        let Made { read, shown } = &self.made[place];
        let made = changed(read).and_then(|read| Ok(Made { read, shown: changed(shown)? }));
        self.made[place] = made.map_err(refused)?;
        Ok(())
    }

    /// Changes a copy. What Fusion's libraries hold cannot be changed.
    pub fn change_material(&mut self, named: &Named, change: impl FnOnce(&mut Material)) -> Result<()> {
        if !self.is_copy::<Material>(&named.id) {
            return Err(of_library(named));
        }
        let mut material = self.entry::<Material>(&named.id)?.clone();
        change(&mut material);
        self.library.change_material(material).map_err(refused)
    }
}

impl Names {
    /// Each entry comes once for every name that it has in Fusion's libraries. After all of those come the words that
    /// designs look for and that no name contains, as if they were names: "Generic", "ice". So a design that goes through
    /// the names finds the same entry as `Shelf::containing`. When two entries have one name, the first counts.
    ///
    /// The order is that of our library, which says nothing about Fusion's. Only the look that comes `first` is chosen.
    fn list(entries: &[(&Head, &[String])], first: Option<&str>) -> Names {
        let names = entries.iter().flat_map(|(head, _)| head.fusion_names.iter().map(|name| (&head.id, name)));
        let words = entries.iter().flat_map(|(head, words)| words.iter().map(|word| (&head.id, word)));
        let mut listed: Vec<Named> = Vec::new();
        let mut add = |(id, name): (&String, &String)| {
            if !listed.iter().any(|other| *other.name == **name) {
                listed.push(Named { id: id.as_str().into(), name: name.as_str().into() });
            }
            listed.len()
        };
        let named = names.map(&mut add).last().unwrap_or(0);
        words.for_each(|word| {
            add(word);
        });
        if let Some(place) = first.and_then(|first| listed[..named].iter().position(|name| *name.id == *first)) {
            listed[..=place].rotate_right(1);
        }
        Names { listed, named, copies: Vec::new() }
    }
}

fn of_library(named: &Named) -> Error {
    Error::refused(format!("'{}' belongs to a library and cannot be changed", named.name))
}

fn refused(error: material::Error) -> Error {
    Error::refused(error.faults.join("; "))
}
