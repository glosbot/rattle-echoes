// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The materials and looks together: read from files, checked, exported and imported.

use crate::assigned::NONE;
use crate::entry::{Entry, Form, Stored};
use crate::error::{Error, Why};
use crate::fields::Fields;
use crate::layout::{lay_out, list_of, take};
use crate::look::Look;
use crate::material::Material;
use crate::old;
use crate::shelf::Shelf;
use io::json::Json;
use std::fs;
use std::path::Path;

/// The first field of every file.
pub const FORMAT: &str = "materials-1";

/// The materials and looks that the program knows.
#[derive(Clone, Debug)]
pub struct Library {
    /// What parts are made of.
    pub materials: Shelf<Material>,
    /// How parts look.
    pub looks: Shelf<Look>,
}

/// An entry that came in from a file.
#[derive(Clone, Debug, PartialEq)]
pub struct Imported {
    /// "material" or "look".
    pub kind: &'static str,
    /// Its id in the file.
    pub wanted: String,
    /// Its id here. It is another one if `wanted` was taken by something else.
    pub id: String,
    /// Names in Fusion and in designs that it had in the file and that stay with another entry here.
    pub lost_names: Vec<String>,
}

impl Library {
    /// Reads and checks a library. Each built-in file is its name and its text; `materials` and `looks` are the texts of
    /// the user's own files. All faults of all files are reported together.
    pub fn read(built_in: &[(String, String)], materials: Option<&str>, looks: Option<&str>) -> Result<Library, Error> {
        let mut library = Library { materials: Shelf::new(), looks: Shelf::new() };
        let mut faults = Vec::new();
        for (name, text) in built_in {
            let mut found = Vec::new();
            if let Some(mut fields) = open(text, &mut found) {
                let materials = fields.list("materials").unwrap_or_default();
                let looks = fields.list("looks").unwrap_or_default();
                fields.close();
                add_all(&mut library.materials, materials, true, &mut found);
                add_all(&mut library.looks, looks, true, &mut found);
            }
            faults.extend(found.into_iter().map(|fault| format!("{name}: {fault}")));
        }
        faults.extend(library.materials.all().filter_map(|material| material.missing(&library)));
        if library.looks.find(NONE).is_err() {
            faults.push(format!("the look {NONE:?} is missing; it stands for \"no material\""));
        }
        for look in library.looks.all() {
            let fault =
                |field| format!("the look {:?} does not state {field:?}; null means that it has none", look.head.id);
            faults.extend(look.unfinished().into_iter().map(fault));
        }
        read_own(&mut library.materials, materials, &mut faults);
        read_own(&mut library.looks, looks, &mut faults);
        Error::unless_empty(Why::Store, faults)?;
        library.settle();
        Ok(library)
    }

    /// Reads all files that end in `.json` in the folder of the built-in library, and the user's own files.
    pub fn open(built_in: &Path, materials: Option<&str>, looks: Option<&str>) -> Result<Library, Error> {
        Library::read(&files(built_in)?, materials, looks)
    }

    /// The small library that comes with the crate: plain looks in neutral colours and a few usual materials. Its page is
    /// `LIBRARY.md`.
    pub fn plain() -> Result<Library, Error> {
        let files = [
            ("looks.json", include_str!("../library/looks.json")),
            ("materials.json", include_str!("../library/materials.json")),
        ];
        Library::read(&files.map(|(name, text)| (name.to_string(), text.to_string())), None, None)
    }

    /// Has to follow whenever own entries come or go.
    pub(crate) fn settle(&mut self) {
        self.materials.settle();
        let looks = self.looks.settle();
        for material in self.materials.built_in_mut() {
            if let Some((_, new)) = looks.iter().find(|(old, _)| material.look.as_deref() == Some(old.as_str())) {
                material.look = Some(new.clone());
            }
        }
    }

    /// What the user should know: own entries that share an id or a name with the library, and what is gone.
    pub fn notices(&self) -> Vec<String> {
        let mut notices = self.notices_of::<Material>();
        notices.extend(self.notices_of::<Look>());
        notices
    }

    /// The same for one list.
    pub(crate) fn notices_of<E: Stored>(&self) -> Vec<String> {
        let shelf = E::shelf(self);
        let mut notices = shelf.shared();
        notices.extend(shelf.own().filter_map(|entry| entry.missing(self)));
        let gone = |id: &String| format!("there is no {} {id:?} any more; it was a favourite", E::kind());
        notices.extend(shelf.lost_favourites().map(gone));
        notices
    }

    /// Replaces the own material that has the same id.
    pub fn change_material(&mut self, material: Material) -> Result<(), Error> {
        match material.missing(self) {
            Some(fault) => Err(Error::new(Why::Wrong, fault)),
            None => self.materials.put(material),
        }
    }

    /// Replaces the own look that has the same id.
    pub fn change_look(&mut self, look: Look) -> Result<(), Error> {
        self.looks.put(look)
    }

    /// The text of a file with these materials and looks. Own looks that the materials use go along.
    pub fn export(&self, materials: &[&str], looks: &[&str]) -> Result<String, Error> {
        let materials = self.materials.in_document(materials)?;
        let mut ids = looks.to_vec();
        for look in materials.iter().filter_map(|material| material.look.as_deref()) {
            if !self.looks.is_built_in(look)? {
                ids.push(look);
            }
        }
        let looks = self.looks.in_document(&ids)?;
        let file = vec![("format", Json::text(FORMAT)), ("materials", list(materials)), ("looks", list(looks))];
        Ok(lay_out(&Json::object(file)))
    }

    /// Takes the entries of an exported file in as the user's own, all or none. An entry that is here already, exactly
    /// the same, is not taken twice. One whose id or name is taken by something else gets a number.
    pub fn import(&mut self, text: &str) -> Result<Vec<Imported>, Error> {
        let mut faults = Vec::new();
        let (mut materials, mut looks) = (Vec::new(), Vec::new());
        if let Some(mut fields) = open(text, &mut faults) {
            materials = fields.list("materials").unwrap_or_default();
            looks = fields.list("looks").unwrap_or_default();
            fields.close();
        }
        Error::unless_empty(Why::Wrong, faults)?;
        self.take_in(materials, looks)
    }

    pub(crate) fn take_in(&mut self, materials: Vec<Json>, looks: Vec<Json>) -> Result<Vec<Imported>, Error> {
        let looks: Vec<Look> = entries(looks)?;
        let materials: Vec<Material> = entries(materials)?;
        let mut library = self.clone();
        let looks: Vec<Imported> = looks.into_iter().map(|look| take_one(&mut library.looks, look)).collect();
        let mut imported = Vec::new();
        for mut material in materials {
            if let Some(look) = looks.iter().find(|look| Some(&look.wanted) == material.look.as_ref()) {
                material.look = Some(look.id.clone());
            }
            if let Some(fault) = material.missing(&library) {
                return Err(Error::new(Why::Wrong, format!("{fault}; import this look first")));
            }
            imported.push(take_one(&mut library.materials, material));
        }
        imported.extend(looks);
        *self = library;
        Ok(imported)
    }
}

/// Opens a file of this program.
fn open<'a>(text: &str, faults: &'a mut Vec<String>) -> Option<Fields<'a>> {
    match Json::read(text.as_bytes()) {
        Ok(value) => with_format(value, faults),
        Err(fault) => {
            faults.push(fault.to_string());
            None
        }
    }
}

fn with_format(value: Json, faults: &mut Vec<String>) -> Option<Fields<'_>> {
    let mut fields = Fields::open("the file".to_string(), value, faults);
    let format = fields.text("format");
    if format == FORMAT {
        return Some(fields);
    }
    fields.fault(&format!("the format is {format:?} and not {FORMAT:?}"));
    None
}

/// The name of the file that keeps the user's own entries.
pub(crate) fn own_file<E: Stored>() -> String {
    format!("{}.json", E::list())
}

/// The text of the file that keeps the user's own entries and favourites.
pub(crate) fn own_text<E: Stored>(library: &Library) -> String {
    let shelf = E::shelf(library);
    lay_out(&Json::object([
        ("format", Json::text(FORMAT)),
        ("revision", Json::Number(shelf.revision as f64)),
        (E::list(), list(shelf.own().collect())),
        ("favourites", list_of(shelf.favourites())),
    ]))
}

/// The text of a file with one entry, which can be imported again.
pub(crate) fn text_of<E: Stored>(entry: &E) -> String {
    lay_out(&Json::object([("format", Json::text(FORMAT)), (E::list(), list(vec![entry]))]))
}

fn read_own<E: Stored>(shelf: &mut Shelf<E>, text: Option<&str>, faults: &mut Vec<String>) {
    let Some(text) = text else { return };
    let mut found = Vec::new();
    match Json::read(text.as_bytes()) {
        Err(fault) => found.push(fault.to_string()),
        Ok(value) => {
            let value = if old::is_old(&value) { old::convert(value) } else { value };
            if let Some(mut fields) = with_format(value, &mut found) {
                let revision = fields.maybe_whole("revision");
                let entries = fields.list(E::list()).unwrap_or_default();
                shelf.set_favourites(fields.texts("favourites"));
                shelf.revision = revision.unwrap_or(1);
                fields.close();
                add_all(shelf, entries, false, &mut found);
            }
        }
    }
    faults.extend(found.into_iter().map(|fault| format!("{}: {fault}", own_file::<E>())));
}

/// Adds the entries of one file. Nothing may come twice among the built-in entries, nor among the user's own.
fn add_all<E: Stored>(shelf: &mut Shelf<E>, entries: Vec<Json>, built_in: bool, faults: &mut Vec<String>) {
    for value in entries {
        let before = faults.len();
        let entry = E::read(value, faults);
        // The rules say little about an entry that could not be read. It is added all the same, so that a material that
        // names it is not at fault, too.
        if faults.len() == before {
            faults.extend(entry.check());
            let what = format!("{} {:?}", E::kind(), entry.head().id);
            faults.extend(shelf.clashes(&entry, built_in).into_iter().map(|clash| format!("{what}: {clash}")));
        }
        shelf.add(entry, built_in);
    }
}

fn list<E: Stored>(entries: Vec<&E>) -> Json {
    Json::List(entries.into_iter().map(|entry| entry.write(Form::File)).collect())
}

/// Reads the entries of an import. They may have the form of a file or of an answer.
fn entries<E: Stored>(values: Vec<Json>) -> Result<Vec<E>, Error> {
    let mut faults = Vec::new();
    let mut entries: Vec<E> = Vec::new();
    for mut value in values {
        for mark in ["builtIn", "favourite", "shared"] {
            take(&mut value, mark);
        }
        let before = faults.len();
        match E::merge(E::blank(), value) {
            Ok(value) => entries.push(E::read(value, &mut faults)),
            Err(fault) => faults.push(fault),
        }
        if faults.len() == before {
            faults.extend(entries[entries.len() - 1].check());
        }
    }
    for (i, entry) in entries.iter().enumerate() {
        let id = &entry.head().id;
        if entries[..i].iter().any(|other| other.head().id == *id) {
            faults.push(format!("the id of {} {id:?} comes twice", E::kind()));
        }
    }
    Error::unless_empty(Why::Wrong, faults)?;
    Ok(entries)
}

fn take_one<E: Entry>(shelf: &mut Shelf<E>, mut entry: E) -> Imported {
    let wanted = entry.head().id.clone();
    let mut imported = Imported { kind: E::kind(), wanted: wanted.clone(), id: wanted.clone(), lost_names: Vec::new() };
    if shelf.find(&wanted).is_ok_and(|other| *other == entry) {
        return imported;
    }
    let taken: Vec<String> = shelf.all().flat_map(|other| other.head().names().cloned()).collect();
    let head = entry.head_mut();
    imported.lost_names = head.names().filter(|name| taken.contains(name)).cloned().collect();
    head.fusion_names.retain(|name| !taken.contains(name));
    head.design_names.retain(|name| !taken.contains(name));
    head.id = shelf.free_id(&wanted);
    head.name = shelf.free_name(&head.name);
    imported.id = head.id.clone();
    shelf.add(entry, false);
    imported
}

fn files(folder: &Path) -> Result<Vec<(String, String)>, Error> {
    let wrong = |path: &Path, error: std::io::Error| Error::new(Why::Store, format!("{}: {error}", path.display()));
    let mut paths = Vec::new();
    for file in fs::read_dir(folder).map_err(|error| wrong(folder, error))? {
        let path = file.map_err(|error| wrong(folder, error))?.path();
        if path.extension().is_some_and(|extension| extension == "json") {
            paths.push(path);
        }
    }
    paths.sort();
    let mut files = Vec::new();
    for path in paths {
        let text = fs::read_to_string(&path).map_err(|error| wrong(&path, error))?;
        files.push((path.display().to_string(), text));
    }
    Ok(files)
}
